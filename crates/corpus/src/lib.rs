//! Evaluation corpus for ocrleaf: page images, ground truth, degradations, scorers, and a peak
//! heap counter. Nothing here needs the network.

mod artwork;
mod cases;
mod degrade;
mod geometry;
mod image;
mod peak_alloc;
mod png_file;
mod prng;
mod rect;
mod score;
mod truth;

pub use artwork::Artwork;
pub use cases::EvalCase;
pub use cases::HELD_OUT;
pub use cases::PAGES;
pub use cases::PROFILES;
pub use cases::Profile;
pub use cases::cases;
pub use cases::pages_dir;
pub use degrade::Degradation;
pub use degrade::Page;
pub use geometry::sin_cos;
pub use image::GrayImage;
pub use peak_alloc::PeakAlloc;
pub use png_file::ImageError;
pub use png_file::decode_png;
pub use png_file::encode_png;
pub use png_file::read_png;
pub use png_file::write_png;
pub use prng::SplitMix64;
pub use rect::Rect;
pub use score::EditOp;
pub use score::align;
pub use score::char_error_rate;
pub use score::line_recall;
pub use score::skew_error;
pub use score::word_accuracy;
pub use truth::BlockKind;
pub use truth::Truth;
pub use truth::TruthChar;
pub use truth::TruthError;
pub use truth::TruthLine;
