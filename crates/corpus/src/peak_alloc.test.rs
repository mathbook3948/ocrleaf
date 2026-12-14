use super::*;

#[test]
#[expect(
    unsafe_code,
    reason = "the test drives the unsafe GlobalAlloc methods directly"
)]
fn tracks_current_and_peak() {
    let alloc = PeakAlloc::new();
    let small = Layout::from_size_align(100, 8).unwrap();
    let large = Layout::from_size_align(1000, 8).unwrap();
    // SAFETY: the layouts have a non-zero size, and each pointer is freed once with its own layout.
    unsafe {
        let a = alloc.alloc(small);
        let b = alloc.alloc_zeroed(large);
        assert_eq!(alloc.current(), 1100);
        alloc.dealloc(b, large);
        assert_eq!(alloc.current(), 100);
        assert_eq!(alloc.peak(), 1100);
        alloc.reset_peak();
        assert_eq!(alloc.peak(), 100);
        let a = alloc.realloc(a, small, 300);
        assert_eq!(alloc.current(), 300);
        assert_eq!(alloc.peak(), 300);
        alloc.dealloc(a, Layout::from_size_align(300, 8).unwrap());
    }
    assert_eq!(alloc.current(), 0);
}

#[test]
#[expect(
    unsafe_code,
    reason = "the test drives the unsafe GlobalAlloc methods directly"
)]
fn thread_counters_follow_the_calling_thread() {
    let alloc = PeakAlloc::new();
    let layout = Layout::from_size_align(512, 8).unwrap();
    let base = alloc.thread_current();
    alloc.reset_thread_peak();
    // SAFETY: the layout has a non-zero size, and the pointer is freed once with its own layout.
    unsafe {
        let pointer = alloc.alloc(layout);
        assert_eq!(alloc.thread_current() - base, 512);
        alloc.dealloc(pointer, layout);
    }
    assert_eq!(alloc.thread_current(), base);
    assert_eq!(alloc.thread_peak() - base, 512);
}
