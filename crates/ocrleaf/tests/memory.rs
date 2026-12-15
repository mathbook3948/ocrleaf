use corpus::GrayImage;
use corpus::PeakAlloc;

#[global_allocator]
static ALLOCATOR: PeakAlloc = PeakAlloc::new();

#[test]
fn peak_counter_sees_a_large_buffer_and_nothing_extra() {
    let live_before = ALLOCATOR.thread_current();
    ALLOCATOR.reset_thread_peak();
    let small = GrayImage::filled(8, 8, 255);
    assert!(ALLOCATOR.thread_peak().saturating_sub(live_before) < 1 << 20);
    drop(small);

    ALLOCATOR.reset_thread_peak();
    let large = GrayImage::filled(2048, 2048, 0);
    assert!(ALLOCATOR.thread_peak().saturating_sub(live_before) >= 4 << 20);
    assert!(ALLOCATOR.thread_current().saturating_sub(live_before) >= 4 << 20);
    drop(large);
    assert_eq!(ALLOCATOR.thread_current(), live_before);
}

use corpus::cases;
use corpus::pages_dir;
use ocrleaf::Limits;
use ocrleaf::Options;
use ocrleaf::Reader;

const BOUND: isize = 20 << 20;

fn a4(page: &str, profile: &str) -> GrayImage {
    let case = cases()
        .into_iter()
        .find(|case| case.page == page && case.profile.name == profile)
        .unwrap();
    let clean = case.load_clean(&pages_dir()).unwrap();
    case.build(&clean).image
}

fn generated_dots(width: usize, height: usize, step: usize) -> GrayImage {
    let mut image = GrayImage::filled(width, height, 255);
    for top in (step..height - step).step_by(step) {
        for left in (step..width - step).step_by(step) {
            for y in top..top + 3 {
                for x in left..left + 3 {
                    image.set(x, y, 0);
                }
            }
        }
    }
    image
}

fn peak_of(
    read: impl FnOnce() -> ocrleaf::Result<ocrleaf::Text>,
) -> (ocrleaf::Result<ocrleaf::Text>, isize) {
    let baseline = ALLOCATOR.thread_current();
    ALLOCATOR.reset_thread_peak();
    let outcome = read();
    (outcome, ALLOCATOR.thread_peak() - baseline)
}

#[test]
fn reading_an_a4_page_through_the_public_api_stays_within_20_megabytes() {
    let image = a4("en-dense", "clean");
    let options = Options::default();
    let (outcome, peak) = peak_of(|| {
        ocrleaf::read_gray(
            image.width,
            image.height,
            Some(300),
            &image.pixels,
            &options,
        )
    });
    let text = outcome.unwrap();
    println!("read_gray peak {peak} bytes for {} lines", text.lines.len());
    assert!(text.lines.len() > 10);
    assert!(peak <= BOUND, "peak {peak}");
}

#[test]
fn streaming_rows_stays_within_20_megabytes_and_never_holds_the_gray_page() {
    let image = a4("ko-report", "scan");
    let options = Options::default();
    let (outcome, peak) = peak_of(|| {
        let mut reader = Reader::new(image.width, image.height, Some(300), &options)?;
        for row in image.pixels.chunks_exact(image.width) {
            reader.push_row(row)?;
        }
        reader.finish()
    });
    assert!(outcome.unwrap().lines.len() > 10);
    println!("streamed peak {peak} bytes");
    assert!(peak <= BOUND, "peak {peak}");
    assert!(peak < (image.width * image.height) as isize);
}

#[test]
fn a_generated_page_of_thousands_of_marks_stays_within_the_bound() {
    let image = generated_dots(2480, 3508, 15);
    let options = Options::default();
    let (outcome, peak) = peak_of(|| {
        ocrleaf::read_gray(
            image.width,
            image.height,
            Some(300),
            &image.pixels,
            &options,
        )
    });
    assert!(outcome.is_ok());
    assert!(peak <= BOUND, "peak {peak}");
}

#[test]
fn a_generated_page_of_marks_in_packed_rows_stays_within_the_bound() {
    let image = generated_dots(2480, 1754, 15);
    let options = Options::default();
    let packed = {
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
    };
    let (outcome, peak) = peak_of(|| {
        let mut reader = Reader::new(image.width, image.height, Some(300), &options)?;
        for row in packed.0.chunks_exact(packed.1) {
            reader.push_bits(row)?;
        }
        reader.finish()
    });
    assert!(outcome.is_ok());
    assert!(peak <= BOUND, "peak {peak}");
}

#[test]
fn a_smaller_limit_bounds_the_heap_it_is_given() {
    let image = a4("en-dense", "clean");
    let mut limits = Limits::default();
    limits.max_memory_bytes = 6 << 20;
    let options = Options::default().limits(limits);
    let (outcome, peak) = peak_of(|| {
        ocrleaf::read_gray(
            image.width,
            image.height,
            Some(300),
            &image.pixels,
            &options,
        )
    });
    outcome.unwrap();
    assert!(peak <= 6 << 20, "peak {peak}");
}
