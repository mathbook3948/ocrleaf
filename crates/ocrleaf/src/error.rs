/// Why a stage refused or gave up on a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StageError {
    /// The page has no pixels, or its resolution is zero.
    InvalidPage,
    /// The page is larger than the stages accept.
    TooLarge,
    /// A row has the wrong length, or the rows do not number the declared height.
    BadRows,
    /// The page holds more components than the stages accept.
    LimitExceeded,
}
