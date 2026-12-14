use std::cell::Cell;

thread_local! {
    static WORK: Cell<u64> = const { Cell::new(0) };
}

/// Counts units of work done by the calling thread, one per loop iteration of a stage.
pub(crate) fn add(units: u64) {
    WORK.with(|work| work.set(work.get() + units));
}

/// Returns the work counted since the last call and starts again from zero.
pub(crate) fn take() -> u64 {
    WORK.with(|work| work.replace(0))
}
