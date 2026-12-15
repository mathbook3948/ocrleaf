use std::fmt;

use crate::budget::Exceeded;
use crate::reader::ReadError;

/// Why a stage refused or gave up on a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StageError {
    /// The page has no pixels, or its resolution is zero.
    InvalidPage,
    /// The page is larger than the stages accept.
    TooLarge,
    /// A row has the wrong length, or the rows do not number the declared height.
    BadRows,
    /// Rows of 8-bit gray and packed 1-bit were mixed in one page.
    MixedRows,
}

/// The kind of failure an [`Error`] reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorKind {
    /// The caller's input is wrong: a row of the wrong length, more or fewer rows than declared,
    /// a size or resolution of zero, or gray and packed rows mixed in one page.
    InvalidInput,
    /// The page needs more memory or work than the [`Limits`](crate::Limits) allow,
    /// or is larger than ocrleaf reads at all.
    LimitExceeded,
    /// A table built into ocrleaf failed to parse. This never happens in a published build.
    CorruptData,
}

/// A failure to read a page: its [`ErrorKind`] and a message that names what failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    kind: ErrorKind,
    message: String,
}

impl Error {
    pub(crate) fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::InvalidInput, message)
    }

    pub(crate) fn limit(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::LimitExceeded, message)
    }

    /// The kind of failure.
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

/// The result of an ocrleaf call.
pub type Result<T> = std::result::Result<T, Error>;

impl From<StageError> for Error {
    fn from(error: StageError) -> Self {
        match error {
            StageError::InvalidPage => Self::invalid("the page has no pixels or no resolution"),
            StageError::TooLarge => Self::limit("the page is larger than ocrleaf reads"),
            StageError::BadRows => Self::invalid(
                "a row has the wrong length, or the rows do not number the declared height",
            ),
            StageError::MixedRows => {
                Self::invalid("rows of 8-bit gray and packed 1-bit were mixed in one page")
            }
        }
    }
}

impl From<Exceeded> for Error {
    fn from(exceeded: Exceeded) -> Self {
        match exceeded {
            Exceeded::Memory => Self::limit("the page needs more memory than the limit"),
            Exceeded::Work => Self::limit("the page takes more work than the limit"),
        }
    }
}

impl From<ReadError> for Error {
    fn from(error: ReadError) -> Self {
        match error {
            ReadError::Stage(stage) => stage.into(),
            ReadError::Limit(exceeded) => exceeded.into(),
            ReadError::Templates(_) => {
                Self::new(ErrorKind::CorruptData, "the built-in templates are damaged")
            }
            ReadError::Bigrams(_) => Self::new(
                ErrorKind::CorruptData,
                "the built-in language model is damaged",
            ),
        }
    }
}
