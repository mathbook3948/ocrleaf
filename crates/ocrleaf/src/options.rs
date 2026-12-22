use std::num::NonZeroUsize;
use std::sync::OnceLock;
use std::thread;

/// Bounds on the resources that reading one page may take.
///
/// A page that passes a bound fails with [`ErrorKind::LimitExceeded`](crate::ErrorKind::LimitExceeded)
/// rather than taking more. The memory bound covers what ocrleaf allocates while it reads, which
/// is the packed page, the working buffers of every stage, and the text it returns, and it does
/// not cover the pixels the caller holds.
///
/// Start from [`Limits::default`] and change the fields you need, so that a bound added later
/// keeps its default:
///
/// ```
/// let mut limits = ocrleaf::Limits::default();
/// limits.max_memory_bytes = 8 * 1024 * 1024;
/// # let _ = limits;
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Limits {
    /// The most pixels the input image may have, whatever its resolution.
    pub max_pixels: u64,
    /// The most bytes ocrleaf may hold at one time while it reads the page.
    ///
    /// A page that is too large for it fails, and a page that holds more components than it can afford is read from its largest components.
    /// The default fits an A4 page at 300 dpi with room to spare.
    pub max_memory_bytes: usize,
    /// The most connected pieces of ink, larger than a speck of dust, the page reads. A page that
    /// holds more, such as a page of noise or a dithered photo, is read from its largest pieces,
    /// which keeps the text on it, and the smallest are dropped.
    pub max_components: usize,
    /// The most units of work the whole page may take, where a unit is about one step of a loop
    /// over the pixels, components, or candidate characters. The work of a page is the same on
    /// every machine, so the bound is a fixed amount of work and not a time.
    pub max_work: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_pixels: crate::input::MAX_PIXELS,
            max_memory_bytes: 20 * 1024 * 1024,
            max_components: 40_000,
            max_work: 100_000_000_000,
        }
    }
}

pub(crate) const DEFAULT_MIN_PERMILLE: u16 = 200;

/// Settings for reading one page.
///
/// Start from [`Options::default`] and set what you need with the builder methods, so that a
/// setting added later keeps its default:
///
/// ```
/// let options = ocrleaf::Options::default()
///     .limits(ocrleaf::Limits::default())
///     .language_model(false)
///     .min_confidence(0.2);
/// # let _ = options;
/// ```
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Options {
    pub(crate) limits: Limits,
    pub(crate) language_model: bool,
    pub(crate) min_permille: u16,
    pub(crate) threads: Option<NonZeroUsize>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            limits: Limits::default(),
            language_model: true,
            min_permille: DEFAULT_MIN_PERMILLE,
            threads: None,
        }
    }
}

impl Options {
    /// Reads within `limits` instead of the default [`Limits`].
    #[must_use]
    pub fn limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// The most threads a read uses at one time, the calling thread among them, so `1` reads on
    /// the calling thread alone and `0` reads like `1`. By default a read uses as many as
    /// [`std::thread::available_parallelism`] reports. The text read is the same for every
    /// number, and a caller that reads several pages at once does well to set `1`.
    #[must_use]
    pub fn threads(mut self, threads: usize) -> Self {
        self.threads = Some(NonZeroUsize::new(threads).unwrap_or(NonZeroUsize::MIN));
        self
    }

    /// The threads a read may use.
    pub(crate) fn thread_count(&self) -> usize {
        static OFFERED: OnceLock<usize> = OnceLock::new();
        let offered = || thread::available_parallelism().map_or(1, NonZeroUsize::get);
        self.threads
            .map_or_else(|| *OFFERED.get_or_init(offered), NonZeroUsize::get)
    }

    /// Whether a character bigram model helps choose between characters that look alike, which
    /// is on by default. It improves the text of most pages and costs a little time.
    #[must_use]
    pub fn language_model(mut self, enabled: bool) -> Self {
        self.language_model = enabled;
        self
    }

    /// Drops the words whose confidence is below `threshold`, from 0 to 1, where a value out of
    /// that range is brought into it. At 0 no word is dropped. The default is 0.2, which does not
    /// raise the error rate of the pages the recognizer was tuned on and drops the words that
    /// match their templates worst.
    #[must_use]
    pub fn min_confidence(mut self, threshold: f32) -> Self {
        self.min_permille = (threshold.clamp(0.0, 1.0) * 1000.0).round() as u16;
        self
    }
}
