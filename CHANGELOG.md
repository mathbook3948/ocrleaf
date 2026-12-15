# Changelog

All notable changes to `ocrleaf` are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html). A released section's heading is exactly `## <version>`, such as `## 0.1.0`.

## Unreleased

### Added

- Internal page stages for streaming input, adaptive binarization, connected components, rules, skew, and text lines, with no public API yet.
- Internal character recognizer: gradient features, a linear discriminant projection, nearest class centroid matching with coarse pruning, and size and position context, over embedded templates for Hangul, hanzi, kana, Latin, and common symbols.
- Internal page reader with no public API yet: an over-segmentation lattice, beam search over recognizer scores with an optional character bigram language model (`crates/ocrleaf/data/bigram.bin`, built by `mise run lm`), word spacing, and orientation by recognition sampling.
