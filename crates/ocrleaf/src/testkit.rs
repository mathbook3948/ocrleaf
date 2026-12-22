use corpus::GrayImage;
use corpus::SplitMix64;

use crate::bitmap::BitPage;
use crate::components::Component;
use crate::input::Scale;

/// The peak heap no read may pass, which is the default memory limit.
pub(crate) const HEAP_BOUND: isize = 20 << 20;

/// The top rows of the clean `ko-minutes` page.
pub(crate) fn small_page(height: usize) -> GrayImage {
    let case = corpus::find_case("ko-minutes", "clean");
    let clean = case.load_clean(&corpus::pages_dir()).unwrap().image;
    GrayImage {
        width: clean.width,
        height,
        pixels: clean.pixels[..clean.width * height].to_vec(),
    }
}

/// A page of `columns` by `rows` copies of the top left `tile_width` by `tile_height` pixels.
pub(crate) fn tiled(
    clean: &GrayImage,
    (tile_width, tile_height): (usize, usize),
    columns: usize,
    rows: usize,
) -> GrayImage {
    let mut image = GrayImage::filled(tile_width * columns, tile_height * rows, 255);
    for y in 0..image.height {
        for x in 0..image.width {
            image.set(x, y, clean.get(x % tile_width, y % tile_height));
        }
    }
    image
}

pub(crate) fn bits_from(
    width: usize,
    height: usize,
    ink: impl Fn(usize, usize) -> bool,
) -> BitPage {
    let mut page = BitPage::with_rows(width, height);
    let mut words = vec![0u64; page.words_per_row()];
    for y in 0..height {
        words.fill(0);
        for x in 0..width {
            if ink(x, y) {
                words[x / 64] |= 1 << (x % 64);
            }
        }
        page.push_row(&words);
    }
    page
}

pub(crate) fn component(x0: u32, y0: u32, x1: u32, y1: u32) -> Component {
    Component {
        x0,
        y0,
        x1,
        y1,
        pixels: (x1 - x0) * (y1 - y0) * 6 / 10,
        edges: 4 * (x1 - x0 + y1 - y0),
    }
}

pub(crate) fn scale_300(width: usize, height: usize) -> Scale {
    Scale {
        input_width: width,
        input_height: height,
        width,
        height,
        dpi: 300,
    }
}

pub(crate) fn dots(width: usize, height: usize, side: usize, step: usize) -> GrayImage {
    dotted_rows(width, height, step, side, step)
}

pub(crate) fn dotted_rows(
    width: usize,
    height: usize,
    pitch: usize,
    side: usize,
    step: usize,
) -> GrayImage {
    let mut image = GrayImage::filled(width, height, 255);
    for top in (pitch..height - pitch).step_by(pitch) {
        for left in (step..width - step).step_by(step) {
            for y in top..top + side {
                for x in left..left + side {
                    image.set(x, y, 0);
                }
            }
        }
    }
    image
}

const BAYER: [[u32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

pub(crate) fn dithered(
    clean: &GrayImage,
    left: usize,
    top: usize,
    side: usize,
    level: u32,
    seed: u64,
) -> GrayImage {
    let mut image = clean.clone();
    let mut rng = SplitMix64::new(seed);
    for y in top..top + side {
        for x in left..left + side {
            let ink = if seed == 0 {
                BAYER[y % 4][x % 4] < level
            } else {
                rng.below(16) < level
            };
            image.set(x, y, if ink { 0 } else { 255 });
        }
    }
    image
}

pub(crate) fn dense_stripe_page(
    width: usize,
    height: usize,
    bar: usize,
    ink: usize,
    gap: usize,
) -> GrayImage {
    let mut image = GrayImage::filled(width, height, 255);
    let top = height / 2 - bar / 2;
    let wall = 1;
    for y in top..top + bar {
        for x in 0..width {
            let column = x % (ink + gap);
            let edge = y < top + wall || y + wall >= top + bar;
            if column < ink && (edge || column < wall || column + wall >= ink) {
                image.set(x, y, 0);
            }
        }
    }
    image
}
