use crate::work;

/// The limit a page passed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Exceeded {
    /// The page needs more bytes than the memory limit.
    Memory,
    /// The page takes more work than the limit.
    Work,
}

/// What a page may use: bytes that are charged before they are allocated and released when they
/// are dropped, and the units of work the stages count. Every buffer whose size the page decides
/// is charged by the stage that allocates it, from the sizes alone, so the charge is an upper bound
/// that does not wait for the allocator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Governor {
    memory: usize,
    used: usize,
    peak: usize,
    work_limit: u64,
    work: u64,
}

impl Governor {
    pub(crate) fn new(memory: usize, work_limit: u64) -> Self {
        Self {
            memory,
            used: 0,
            peak: 0,
            work_limit,
            work: 0,
        }
    }

    #[cfg(any(test, feature = "build"))]
    pub(crate) fn unlimited() -> Self {
        Self::new(usize::MAX, u64::MAX)
    }

    /// Takes `bytes` from the memory that is left.
    pub(crate) fn charge(&mut self, bytes: usize) -> Result<(), Exceeded> {
        let total = self.used.checked_add(bytes).ok_or(Exceeded::Memory)?;
        if total > self.memory {
            return Err(Exceeded::Memory);
        }
        self.used = total;
        self.peak = self.peak.max(total);
        Ok(())
    }

    /// Gives back bytes that were charged.
    pub(crate) fn release(&mut self, bytes: usize) {
        self.used = self.used.saturating_sub(bytes);
    }

    /// The bytes that can still be charged.
    pub(crate) fn available(&self) -> usize {
        self.memory.saturating_sub(self.used)
    }

    #[cfg(test)]
    /// The most bytes that were charged at one time.
    pub(crate) fn peak(&self) -> usize {
        self.peak
    }

    /// Adds the work the calling thread counted since the last call, and fails when the total
    /// passes the limit.
    pub(crate) fn spend(&mut self) -> Result<(), Exceeded> {
        self.work = self.work.saturating_add(work::take());
        if self.work > self.work_limit {
            return Err(Exceeded::Work);
        }
        Ok(())
    }

    /// Forgets the work the calling thread counted so far, which belongs to nobody here.
    pub(crate) fn begin(&self) {
        work::take();
    }

    #[cfg(test)]
    /// The units of work counted so far.
    pub(crate) fn work(&self) -> u64 {
        self.work
    }
}

#[cfg(test)]
#[path = "budget.test.rs"]
mod tests;
