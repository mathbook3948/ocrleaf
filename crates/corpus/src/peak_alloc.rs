use std::alloc::GlobalAlloc;
use std::alloc::Layout;
use std::alloc::System;
use std::cell::Cell;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;

thread_local! {
    static LOCAL_CURRENT: Cell<isize> = const { Cell::new(0) };
    static LOCAL_PEAK: Cell<isize> = const { Cell::new(0) };
}

/// A global allocator that delegates to the system allocator and tracks live and peak bytes.
///
/// Install it with `#[global_allocator]` in a test binary. The process-wide counters cover every
/// thread, so count only one test at a time with them, or use the per-thread counters, which see
/// only the allocations made on the calling thread.
#[derive(Debug)]
pub struct PeakAlloc {
    current: AtomicUsize,
    peak: AtomicUsize,
}

impl PeakAlloc {
    pub const fn new() -> Self {
        Self {
            current: AtomicUsize::new(0),
            peak: AtomicUsize::new(0),
        }
    }

    /// Bytes allocated and not yet freed.
    pub fn current(&self) -> usize {
        self.current.load(Ordering::SeqCst)
    }

    /// The most bytes that were live at once since the last reset.
    pub fn peak(&self) -> usize {
        self.peak.load(Ordering::SeqCst)
    }

    /// Restarts the peak from the bytes live now.
    pub fn reset_peak(&self) {
        self.peak.store(self.current(), Ordering::SeqCst);
    }

    /// Bytes the calling thread allocated minus the bytes it freed, which is negative when it
    /// frees more than it allocated.
    pub fn thread_current(&self) -> isize {
        LOCAL_CURRENT.with(Cell::get)
    }

    /// The most `thread_current` reached on the calling thread since the last thread reset.
    pub fn thread_peak(&self) -> isize {
        LOCAL_PEAK.with(Cell::get)
    }

    /// Restarts the calling thread's peak from its current bytes.
    pub fn reset_thread_peak(&self) {
        LOCAL_PEAK.with(|peak| peak.set(self.thread_current()));
    }

    fn grow(&self, bytes: usize) {
        LOCAL_CURRENT.with(|current| {
            let now = current.get() + bytes as isize;
            current.set(now);
            LOCAL_PEAK.with(|peak| peak.set(peak.get().max(now)));
        });
        let now = self.current.fetch_add(bytes, Ordering::SeqCst) + bytes;
        self.peak.fetch_max(now, Ordering::SeqCst);
    }

    fn shrink(&self, bytes: usize) {
        LOCAL_CURRENT.with(|current| current.set(current.get() - bytes as isize));
        self.current.fetch_sub(bytes, Ordering::SeqCst);
    }
}

impl Default for PeakAlloc {
    fn default() -> Self {
        Self::new()
    }
}

#[expect(
    unsafe_code,
    reason = "a global allocator must implement the unsafe GlobalAlloc trait, and this one only delegates to System"
)]
unsafe impl GlobalAlloc for PeakAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller upholds the GlobalAlloc contract for this layout, and System takes it as is.
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            self.grow(layout.size());
        }
        pointer
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller upholds the GlobalAlloc contract for this layout, and System takes it as is.
        let pointer = unsafe { System.alloc_zeroed(layout) };
        if !pointer.is_null() {
            self.grow(layout.size());
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: the caller passes a pointer and layout from this allocator, which System made.
        unsafe { System.dealloc(pointer, layout) };
        self.shrink(layout.size());
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: the caller passes a pointer and layout from this allocator, which System made.
        let moved = unsafe { System.realloc(pointer, layout, new_size) };
        if !moved.is_null() {
            self.shrink(layout.size());
            self.grow(new_size);
        }
        moved
    }
}

#[cfg(test)]
#[path = "peak_alloc.test.rs"]
mod tests;
