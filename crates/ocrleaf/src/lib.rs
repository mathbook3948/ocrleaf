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

mod binarize;
mod bitmap;
mod components;
mod error;
mod input;
mod lines;
mod pipeline;
mod rules;
mod shapes;
mod skew;
mod stats;
#[cfg(test)]
mod testkit;
mod trig;
mod work;
