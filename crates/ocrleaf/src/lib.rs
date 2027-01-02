//! Reads the text of printed document images.
//!
//! ocrleaf is an optical character recognizer for printed, structured documents, such as office
//! documents exported to PDF and their scans. It is written in pure Rust, uses no trained model,
//! and keeps its peak memory within a limit that defaults to 20 MiB.
//!
//! A page arrives row by row, as 8-bit gray with [`Reader::push_row`] or as packed 1-bit with
//! [`Reader::push_bits`], so that a caller decoding an image never holds the whole gray page:
//!
//! ```
//! # let (width, height) = (96, 64);
//! # let row = vec![255u8; width];
//! let options = ocrleaf::Options::default();
//! let mut reader = ocrleaf::Reader::new(width, height, Some(300), &options)?;
//! for _ in 0..height {
//!     reader.push_row(&row)?;
//! }
//! let text = reader.finish()?;
//! for line in &text.lines {
//!     println!("{}", line.text);
//! }
//! # assert!(text.lines.is_empty());
//! # Ok::<(), ocrleaf::Error>(())
//! ```
//!
//! A page that is already in memory reads with [`read_gray`], and the resolution may be unknown:
//!
//! ```no_run
//! # let (width, height, pixels) = (2480, 3508, vec![255u8; 2480 * 3508]);
//! let text = ocrleaf::read_gray(width, height, None, &pixels, &ocrleaf::Options::default())?;
//! println!("{}", text.to_plain_string());
//! # Ok::<(), ocrleaf::Error>(())
//! ```
//!
//! [`Text`] holds the lines in reading order, each with its words, their boxes in pixels of the
//! input image, and a confidence per word. It also holds the straight rules of the page, which
//! are table borders and underlines, and the rotation and skew of the page. A page that passes
//! one of the [`Limits`] fails with an [`Error`] of kind [`ErrorKind::LimitExceeded`], and a
//! hostile image fails with an error or yields what can be read, and never panics.
//!
//! The recognizer works at 300 dpi, and a page above that is averaged down while a page below it
//! is enlarged. Pass the resolution of the image when it is known, and pass `None` for a picture
//! such as a screenshot, whose small text is then enlarged by its height.

#![warn(missing_docs)]

#[cfg(test)]
#[global_allocator]
static ALLOCATOR: corpus::PeakAlloc = corpus::PeakAlloc::new();

mod bigram_file;
mod binarize;
mod bitmap;
mod budget;
mod components;
mod decode;
mod error;
mod features;
#[cfg(any(test, feature = "build"))]
mod floors;
mod grid;
mod input;
mod lattice;
mod lines;
mod options;
mod orient;
mod pair_file;
mod pipeline;
#[cfg(feature = "build")]
mod probe;
mod reader;
mod recognizer;
mod rules;
mod script;
mod shapes;
mod skew;
mod stats;
mod stream;
mod tables;
mod template_file;
#[cfg(test)]
mod testkit;
mod text;
mod texture;
mod trig;
mod work;

pub use error::Error;
pub use error::ErrorKind;
pub use error::Result;
pub use options::Limits;
pub use options::Options;
pub use stream::Reader;
pub use stream::read_gray;
pub use text::Line;
pub use text::Rect;
pub use text::Rule;
pub use text::Table;
pub use text::Text;
pub use text::Word;

/// The feature extractor and the template file format, for the tool that builds the templates.
///
/// This module exists only under the `build` feature, which is off by default, and it is not
/// part of the stable API.
#[cfg(feature = "build")]
pub mod build {
    pub use crate::bigram_file::BigramData;
    pub use crate::bigram_file::BigramError;
    pub use crate::bigram_file::Bigrams;
    pub use crate::bigram_file::DecodeParams;
    pub use crate::bigram_file::chars_hash;
    pub use crate::bigram_file::serialize as serialize_bigrams;
    pub use crate::bigram_file::with_params as bigrams_with_params;
    pub use crate::features::DIRECTIONS;
    pub use crate::features::FEATURE_DIM;
    pub use crate::features::FEATURE_NORM;
    pub use crate::features::Feature;
    pub use crate::features::GRID;
    pub use crate::features::RASTER_SIDE;
    pub use crate::features::Scratch;
    pub use crate::features::extract;
    pub use crate::features::isqrt;
    pub use crate::floors::FLOOR_SCRIPTS;
    pub use crate::floors::GLYPH_FLOORS;
    pub use crate::floors::missed_floors;
    pub use crate::floors::script_of;
    pub use crate::pair_file::Pair;
    pub use crate::pair_file::WEIGHT_PEAK;
    pub use crate::pair_file::serialize as serialize_pairs;
    pub use crate::probe::Harvester;
    pub use crate::probe::Hits;
    pub use crate::probe::PageProbe;
    pub use crate::probe::Probe;
    pub use crate::probe::ProbeLine;
    pub use crate::probe::ProbePage;
    pub use crate::recognizer::is_full_width_mark;
    pub use crate::template_file::ClassShape;
    pub use crate::template_file::Params;
    pub use crate::template_file::TemplateData;
    pub use crate::template_file::Templates;
    pub use crate::template_file::serialize;
    pub use crate::template_file::with_params as templates_with_params;
}
