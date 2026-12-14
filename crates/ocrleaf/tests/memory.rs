use corpus::GrayImage;
use corpus::PeakAlloc;

#[global_allocator]
static ALLOCATOR: PeakAlloc = PeakAlloc::new();

#[test]
fn peak_counter_sees_a_large_buffer_and_nothing_extra() {
    let live_before = ALLOCATOR.current();
    ALLOCATOR.reset_peak();
    let small = GrayImage::filled(8, 8, 255);
    assert!(ALLOCATOR.peak().saturating_sub(live_before) < 1 << 20);
    drop(small);

    ALLOCATOR.reset_peak();
    let large = GrayImage::filled(2048, 2048, 0);
    assert!(ALLOCATOR.peak().saturating_sub(live_before) >= 4 << 20);
    assert!(ALLOCATOR.current().saturating_sub(live_before) >= 4 << 20);
    drop(large);
    assert_eq!(ALLOCATOR.current(), live_before);
}
