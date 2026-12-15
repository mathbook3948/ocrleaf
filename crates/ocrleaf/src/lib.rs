//! Reads the text of printed document images.
//!
//! ocrleaf is an optical character recognizer for printed, structured documents, such as office
//! documents exported to PDF and their scans. It is written in pure Rust, uses no trained model,
//! and keeps its peak memory within a fixed bound.

#![warn(missing_docs)]
#![allow(
    dead_code,
    reason = "the stages are wired to the public API when recognition exists"
)]

#[cfg(test)]
#[global_allocator]
static ALLOCATOR: corpus::PeakAlloc = corpus::PeakAlloc::new();

mod bigram_file;
mod binarize;
mod bitmap;
mod components;
mod decode;
mod error;
mod features;
mod input;
mod lattice;
mod lines;
mod orient;
mod pipeline;
#[cfg(feature = "build")]
mod probe;
mod reader;
mod recognizer;
mod rules;
mod shapes;
mod skew;
mod stats;
mod template_file;
#[cfg(test)]
mod testkit;
mod trig;
mod work;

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
    pub use crate::features::DIRECTIONS;
    pub use crate::features::FEATURE_DIM;
    pub use crate::features::FEATURE_NORM;
    pub use crate::features::Feature;
    pub use crate::features::GRID;
    pub use crate::features::RASTER_SIDE;
    pub use crate::features::Scratch;
    pub use crate::features::extract;
    pub use crate::features::isqrt;
    pub use crate::probe::DecodeProbe;
    pub use crate::probe::Harvester;
    pub use crate::probe::Hits;
    pub use crate::probe::Probe;
    pub use crate::probe::ProbeLine;
    pub use crate::probe::ProbePage;
    pub use crate::probe::ScoredPage;
    pub use crate::template_file::ClassShape;
    pub use crate::template_file::Params;
    pub use crate::template_file::TemplateData;
    pub use crate::template_file::Templates;
    pub use crate::template_file::serialize;
}
