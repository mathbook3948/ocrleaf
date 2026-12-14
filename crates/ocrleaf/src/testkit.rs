use crate::bitmap::BitPage;
use crate::components::Component;
use crate::input::Scale;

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
