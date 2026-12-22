use crate::bitmap::BitPage;
use crate::budget::Governor;
use crate::error::Error;
use crate::error::Result;
use crate::input::PageSpec;
use crate::input::Scale;
use crate::options::Options;
use crate::pipeline::Intake;
use crate::reader::Engine;
use crate::reader::ReadOptions;
use crate::reader::page::read_bits_with;
use crate::text::Text;

const UNKNOWN_DPI: u32 = 300;
const COLUMN_BYTES: usize = 64;

fn page_bytes(scale: Scale) -> usize {
    scale
        .width
        .div_ceil(64)
        .saturating_mul(8)
        .saturating_mul(scale.height)
}

fn working_bytes(scale: Scale) -> usize {
    let radius = (25 * scale.dpi as usize).div_ceil(300) + 1;
    scale
        .width
        .saturating_mul(COLUMN_BYTES + 2 * radius)
        .saturating_add(scale.input_width.saturating_mul(2))
}

/// Reads one page from rows that arrive one at a time, holding a few rows and the packed page,
/// never the gray page.
///
/// Make one with [`Reader::new`], hand over every row from the top with [`Reader::push_row`] for
/// 8-bit gray or with [`Reader::push_bits`] for packed 1-bit, and end with [`Reader::finish`].
/// The rows of one page are all of one kind. An error ends the page, and every later call returns
/// an error too.
///
/// ```
/// let (width, height) = (96, 64);
/// let blank = vec![255u8; width];
/// let mut reader = ocrleaf::Reader::new(width, height, Some(300), &ocrleaf::Options::default())?;
/// for _ in 0..height {
///     reader.push_row(&blank)?;
/// }
/// let text = reader.finish()?;
/// assert!(text.lines.is_empty());
/// # Ok::<(), ocrleaf::Error>(())
/// ```
#[derive(Debug)]
pub struct Reader {
    options: Options,
    intake: Option<Intake>,
    governor: Governor,
    working: usize,
    failed: Option<Error>,
}

impl Reader {
    /// Starts a page of `width` by `height` pixels, scanned at `dpi` dots per inch.
    ///
    /// The resolution sets the size of the glyphs ocrleaf expects, so pass the one the image
    /// has when it is known, such as from the page's transformation matrix in a PDF. When it
    /// is `None`, the image is read as 300 dpi, which suits a page scanned or rendered at a normal
    /// resolution and reads a small picture of text, such as a screenshot, poorly. Estimating
    /// the resolution from the text would need the whole image first, which streaming rows
    /// cannot offer. A resolution of `Some(0)` is an error.
    ///
    /// This fails with [`ErrorKind::InvalidInput`](crate::ErrorKind::InvalidInput) for a size
    /// of zero, and with [`ErrorKind::LimitExceeded`](crate::ErrorKind::LimitExceeded) when the
    /// page has more pixels than [`Limits::max_pixels`](crate::Limits::max_pixels), is larger
    /// than ocrleaf reads, or cannot be read within
    /// [`Limits::max_memory_bytes`](crate::Limits::max_memory_bytes).
    pub fn new(width: usize, height: usize, dpi: Option<u32>, options: &Options) -> Result<Self> {
        let dpi = dpi.unwrap_or(UNKNOWN_DPI);
        if width == 0 || height == 0 || dpi == 0 {
            return Err(Error::invalid("the page has no pixels or no resolution"));
        }
        let pixels = (width as u64).saturating_mul(height as u64);
        if pixels > options.limits.max_pixels {
            return Err(Error::limit("the page has more pixels than the limit"));
        }
        let intake = Intake::new(PageSpec { width, height, dpi })?;
        let scale = intake.scale();
        let working = working_bytes(scale);
        let mut governor = Governor::new(options.limits.max_memory_bytes, options.limits.max_work);
        governor
            .charge(page_bytes(scale).saturating_add(working))
            .map_err(Error::from)?;
        Ok(Self {
            options: options.clone(),
            intake: Some(intake),
            governor,
            working,
            failed: None,
        })
    }

    fn push(&mut self, row: &[u8], bits: bool) -> Result<()> {
        if let Some(error) = &self.failed {
            return Err(error.clone());
        }
        let Some(intake) = self.intake.as_mut() else {
            return Err(Error::invalid("the page is finished"));
        };
        self.governor.begin();
        let pushed = if bits {
            intake.push_bits(row)
        } else {
            intake.push_gray(row)
        };
        let outcome = pushed.map_err(Error::from).and_then(|()| {
            self.governor
                .spend()
                .map_err(|_| Error::limit("the page takes more work than the limit"))
        });
        if let Err(error) = &outcome {
            self.failed = Some(error.clone());
        }
        outcome
    }

    /// Hands over the next row of 8-bit gray, from the top of the page. A pixel of 0 is black and
    /// 255 is white, and the row is `width` bytes long.
    ///
    /// This fails with [`ErrorKind::InvalidInput`](crate::ErrorKind::InvalidInput) for a row of
    /// the wrong length, for a row past the declared height, and for a page that began with
    /// packed rows.
    pub fn push_row(&mut self, row: &[u8]) -> Result<()> {
        self.push(row, false)
    }

    /// Hands over the next row of packed 1-bit, from the top of the page. The first pixel is the
    /// high bit of the first byte, 0 is black and 1 is white as PDF has it for a
    /// 1-bit image with its default decode array, and the row is `width.div_ceil(8)` bytes long. The bits past `width` are ignored.
    ///
    /// Such rows are what a PDF image, a fax decoder, or a JBIG2 decoder produces, passed as decoded. At 200 to 300 dpi they skip
    /// binarization and go into the page as they are, and at other resolutions they are
    /// resampled like gray rows before binarization. This fails like [`Reader::push_row`].
    pub fn push_bits(&mut self, row: &[u8]) -> Result<()> {
        self.push(row, true)
    }

    /// Ends the page and reads it.
    ///
    /// This fails with [`ErrorKind::InvalidInput`](crate::ErrorKind::InvalidInput) when fewer
    /// rows arrived than the height, and with
    /// [`ErrorKind::LimitExceeded`](crate::ErrorKind::LimitExceeded) when a limit is passed.
    pub fn finish(mut self) -> Result<Text> {
        self.finish_in_place()
    }

    fn finish_in_place(&mut self) -> Result<Text> {
        if let Some(error) = self.failed.take() {
            return Err(error);
        }
        let Some(intake) = self.intake.take() else {
            return Err(Error::invalid("the page is finished"));
        };
        self.governor.begin();
        let (bits, scale) = intake.finish()?;
        self.governor.release(self.working);
        self.read(&bits, scale)
    }

    fn read(&mut self, bits: &BitPage, scale: Scale) -> Result<Text> {
        self.governor.charge(Engine::embedded_bytes()?)?;
        let mut engine = Engine::new()?;
        engine.threads = self.options.thread_count();
        let options = ReadOptions {
            language_model: self.options.language_model,
            orientation: true,
            min_permille: self.options.min_permille,
            max_components: self.options.limits.max_components,
            ..ReadOptions::default()
        };
        Ok(read_bits_with(
            &mut engine,
            bits,
            scale,
            options,
            &mut self.governor,
        )?)
    }
}

/// Reads a page of 8-bit gray pixels held in one slice, row after row from the top, where 0 is
/// black and 255 is white.
///
/// This is [`Reader`] fed every row of `pixels`, and it fails like it. `pixels` must be
/// `width * height` bytes long, or the call fails with
/// [`ErrorKind::InvalidInput`](crate::ErrorKind::InvalidInput). Prefer [`Reader`] when the rows
/// come from a decoder, since a whole gray page costs `width * height` bytes that no limit here
/// covers.
///
/// ```
/// let (width, height) = (64, 48);
/// let pixels = vec![255u8; width * height];
/// let text = ocrleaf::read_gray(width, height, Some(300), &pixels, &ocrleaf::Options::default())?;
/// assert_eq!(text.to_plain_string(), "");
/// # Ok::<(), ocrleaf::Error>(())
/// ```
pub fn read_gray(
    width: usize,
    height: usize,
    dpi: Option<u32>,
    pixels: &[u8],
    options: &Options,
) -> Result<Text> {
    if width.checked_mul(height) != Some(pixels.len()) {
        return Err(Error::invalid(
            "the pixels do not number width times height",
        ));
    }
    let mut reader = Reader::new(width, height, dpi, options)?;
    for row in pixels.chunks_exact(width) {
        reader.push_row(row)?;
    }
    reader.finish()
}

#[cfg(test)]
#[path = "stream.test.rs"]
mod tests;
