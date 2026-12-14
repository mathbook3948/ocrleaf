//! Reads the text of printed document images.
//!
//! ocrleaf is an optical character recognizer for printed, structured documents, such as office
//! documents exported to PDF and their scans. It is written in pure Rust, uses no trained model,
//! and keeps its peak memory within a fixed bound.

#![warn(missing_docs)]

#[cfg(test)]
#[global_allocator]
static ALLOCATOR: corpus::PeakAlloc = corpus::PeakAlloc::new();

#[allow(
    dead_code,
    reason = "the stages are wired to the public API when recognition exists"
)]
mod binarize;
#[allow(
    dead_code,
    reason = "the stages are wired to the public API when recognition exists"
)]
mod bitmap;
#[allow(
    dead_code,
    reason = "the stages are wired to the public API when recognition exists"
)]
mod components;
#[allow(
    dead_code,
    reason = "the stages are wired to the public API when recognition exists"
)]
mod error;
#[allow(
    dead_code,
    reason = "the stages are wired to the public API when recognition exists"
)]
mod input;
#[allow(
    dead_code,
    reason = "the stages are wired to the public API when recognition exists"
)]
mod lines;
#[allow(
    dead_code,
    reason = "the stages are wired to the public API when recognition exists"
)]
mod pipeline;
#[allow(
    dead_code,
    reason = "the stages are wired to the public API when recognition exists"
)]
mod rules;
#[allow(
    dead_code,
    reason = "the stages are wired to the public API when recognition exists"
)]
mod shapes;
#[allow(
    dead_code,
    reason = "the stages are wired to the public API when recognition exists"
)]
mod skew;
#[allow(
    dead_code,
    reason = "the stages are wired to the public API when recognition exists"
)]
mod stats;
#[cfg(test)]
mod testkit;
#[allow(
    dead_code,
    reason = "the stages are wired to the public API when recognition exists"
)]
mod trig;
#[allow(
    dead_code,
    reason = "the stages are wired to the public API when recognition exists"
)]
mod work;
