use corpus::GrayImage;
use corpus::PeakAlloc;
use ocrleaf::Options;
use ocrleaf::Reader;
use std::panic::AssertUnwindSafe;
use std::panic::catch_unwind;

#[global_allocator]
static ALLOCATOR: PeakAlloc = PeakAlloc::new();

const BOUND: isize = 20 << 20;
const DPIS: [Option<u32>; 10] = [
    None,
    Some(1),
    Some(50),
    Some(72),
    Some(109),
    Some(300),
    Some(600),
    Some(1200),
    Some(2400),
    Some(65535),
];

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }

    fn below(&mut self, bound: usize) -> usize {
        self.next() as usize % bound
    }
}

fn blank(width: usize, height: usize) -> GrayImage {
    GrayImage::filled(width, height, 255)
}

fn fill(image: &mut GrayImage, x0: usize, y0: usize, x1: usize, y1: usize) {
    for y in y0..y1.min(image.height) {
        for x in x0..x1.min(image.width) {
            image.set(x, y, 0);
        }
    }
}

fn noise(rng: &mut Lcg, width: usize, height: usize) -> GrayImage {
    let mut image = blank(width, height);
    let cut = 1 + rng.below(255);
    for pixel in &mut image.pixels {
        *pixel = if rng.below(256) < cut { 0 } else { 255 };
    }
    image
}

fn thin_bars(rng: &mut Lcg, width: usize, height: usize) -> GrayImage {
    let mut image = blank(width, height);
    let step = 2 + rng.below(9);
    let thickness = 1 + rng.below(2);
    if rng.below(2) == 0 {
        for x in (0..width).step_by(step) {
            fill(&mut image, x, 0, x + thickness, height);
        }
    } else {
        for y in (0..height).step_by(step) {
            fill(&mut image, 0, y, width, y + thickness);
        }
    }
    image
}

fn short_line(rng: &mut Lcg, width: usize, height: usize) -> GrayImage {
    let mut image = blank(width, height);
    let line = 1 + rng.below(6);
    let top = rng.below(height.saturating_sub(line) + 1);
    let mut x = rng.below(4);
    while x < width {
        let glyph = 1 + rng.below(2 * line + 1);
        let rise = rng.below(line);
        fill(&mut image, x, top + rise, x + glyph, top + line);
        x += glyph + 1 + rng.below(3 * line + 2);
    }
    image
}

fn text_rows(rng: &mut Lcg, width: usize, height: usize) -> GrayImage {
    let mut image = blank(width, height);
    let line = 2 + rng.below(14);
    let mut top = rng.below(line + 1);
    while top + line <= height {
        let mut x = rng.below(line + 1);
        while x < width {
            let glyph = 1 + rng.below(line);
            let rise = rng.below(line / 2 + 1);
            fill(&mut image, x, top + rise, x + glyph, top + line);
            x += glyph + 1 + rng.below(line + 1);
        }
        top += line + 1 + rng.below(line);
    }
    image
}

fn speck_row(rng: &mut Lcg, width: usize, height: usize) -> GrayImage {
    let mut image = blank(width, height);
    let top = height / 2;
    let mut x = 1 + rng.below(8);
    while x < width {
        let size = 2 + rng.below(3);
        let jitter = rng.below(2);
        fill(&mut image, x, top + jitter, x + size, top + jitter + size);
        x += size + 1 + rng.below(40);
    }
    image
}

fn ragged_edge(rng: &mut Lcg, width: usize, height: usize) -> GrayImage {
    let mut image = blank(width, height);
    let slope = rng.below(5);
    let mut edge = width / 4 + rng.below(width / 4 + 1);
    for y in 0..height {
        edge = (edge + rng.below(3) + width - 1 - slope.min(1)) % width.max(1);
        let dark = (edge..width).filter(|_| rng.below(8) != 0);
        for x in dark {
            image.set(x, y, 0);
        }
    }
    image
}

fn packed(image: &GrayImage) -> (Vec<u8>, usize) {
    let stride = image.width.div_ceil(8);
    let mut rows = vec![0xFFu8; stride * image.height];
    for y in 0..image.height {
        for x in 0..image.width {
            if image.get(x, y) < 128 {
                rows[y * stride + x / 8] &= !(0x80 >> (x % 8));
            }
        }
    }
    (rows, stride)
}

fn run(image: &GrayImage, dpi: Option<u32>) {
    let options = Options::default();
    let _ = ocrleaf::read_gray(image.width, image.height, dpi, &image.pixels, &options);
    if let Ok(mut reader) = Reader::new(image.width, image.height, dpi, &options) {
        for row in image.pixels.chunks_exact(image.width) {
            if reader.push_row(row).is_err() {
                return;
            }
        }
        let _ = reader.finish();
    }
    if let Ok(mut reader) = Reader::new(image.width, image.height, dpi, &options) {
        let (rows, stride) = packed(image);
        for row in rows.chunks_exact(stride) {
            if reader.push_bits(row).is_err() {
                return;
            }
        }
        let _ = reader.finish();
    }
}

fn guarded(label: &str, image: &GrayImage, dpi: Option<u32>) {
    let baseline = ALLOCATOR.thread_current();
    ALLOCATOR.reset_thread_peak();
    let outcome = catch_unwind(AssertUnwindSafe(|| run(image, dpi)));
    let peak = ALLOCATOR.thread_peak() - baseline;
    assert!(
        outcome.is_ok(),
        "panic on {label} {}x{} at {dpi:?}",
        image.width,
        image.height
    );
    assert!(
        peak <= BOUND,
        "peak {peak} on {label} {}x{} at {dpi:?}",
        image.width,
        image.height
    );
}

fn sweep(seed: u64, rounds: usize, largest: usize) {
    let mut rng = Lcg(seed);
    for _ in 0..rounds {
        let width = 1 + rng.below(largest);
        let height = 1 + rng.below(largest);
        let dpi = DPIS[rng.below(DPIS.len())];
        let image = match rng.below(4) {
            0 => ("noise", noise(&mut rng, width, height)),
            1 => ("bars", thin_bars(&mut rng, width, height)),
            2 => ("line", short_line(&mut rng, width, height)),
            _ => ("rows", text_rows(&mut rng, width, height)),
        };
        guarded(image.0, &image.1, dpi);
    }
}

#[test]
fn tiny_images_at_every_dpi_never_panic() {
    for width in 1..=6 {
        for height in 1..=6 {
            for pixel in [0u8, 255] {
                let image = GrayImage::filled(width, height, pixel);
                for dpi in DPIS {
                    guarded("flat", &image, dpi);
                }
            }
        }
    }
}

#[test]
fn one_row_lines_at_every_dpi_never_panic() {
    let mut rng = Lcg(7);
    for height in 1..=3 {
        for _ in 0..6 {
            let width = 1 + rng.below(300);
            let image = short_line(&mut rng, width, height);
            for dpi in DPIS {
                guarded("one-row line", &image, dpi);
            }
        }
    }
}

#[test]
fn random_small_images_never_panic_and_stay_within_the_bound() {
    sweep(1, 150, 48);
}

#[test]
fn random_larger_images_never_panic_and_stay_within_the_bound() {
    sweep(2, 30, 300);
}

#[test]
fn text_like_rows_at_every_dpi_never_panic() {
    let mut rng = Lcg(3);
    for _ in 0..6 {
        let width = 40 + rng.below(260);
        let height = 40 + rng.below(260);
        let image = text_rows(&mut rng, width, height);
        for dpi in DPIS {
            guarded("rows", &image, dpi);
        }
    }
}

#[test]
fn rows_of_specks_at_every_dpi_never_panic() {
    let mut rng = Lcg(11);
    for _ in 0..8 {
        let width = 100 + rng.below(400);
        let height = 20 + rng.below(100);
        let image = speck_row(&mut rng, width, height);
        for dpi in DPIS {
            guarded("specks", &image, dpi);
        }
    }
}

#[test]
fn ragged_edges_at_every_dpi_never_panic() {
    let mut rng = Lcg(13);
    for _ in 0..8 {
        let width = 100 + rng.below(305);
        let height = 100 + rng.below(305);
        let image = ragged_edge(&mut rng, width, height);
        for dpi in DPIS {
            guarded("edge", &image, dpi);
        }
    }
}
