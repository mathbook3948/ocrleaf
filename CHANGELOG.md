# Changelog

All notable changes to `ocrleaf` are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html). A released section's heading is exactly `## <version>`, such as `## 0.1.0`.

## Unreleased

### Added

- Internal page stages for streaming input, adaptive binarization, connected components, rules, skew, and text lines, with no public API yet.
- Internal character recognizer: gradient features, a linear discriminant projection, nearest class centroid matching with coarse pruning, and size and position context, over embedded templates for Hangul, hanzi, kana, Latin, and common symbols.
- Internal page reader with no public API yet: an over-segmentation lattice, beam search over recognizer scores with an optional character bigram language model (`crates/ocrleaf/data/bigram.bin`, built by `mise run lm`), word spacing, and orientation by recognition sampling.
- Public API: `Reader` takes the rows of a page one at a time as 8-bit gray or packed 1-bit, and `read_gray` reads a page held in one slice. `Text` gives the lines in reading order with words, boxes in input pixels and confidences, the rules, and the rotation and skew of the page. `Options` and `Limits` bound the memory (20 MiB by default), the components, the work, and the pixels, and `Error` says why a page failed through its `ErrorKind`. A page with more components than the limit or the memory affords is read from its largest components. The `read_pgm` example reads a PGM file.

### Changed

- Word spacing no longer puts spaces inside runs of Han and kana, measures Hangul syllables from center to center, and lifts the word accuracy of the tuning pages from 63 to 75 percent at 300 dpi.
- The page reader cuts touching letters, charges a cost for joining pieces, and weighs the script of each character against its line, which cuts the character error rate of the tuning pages.
- Small CJK marks such as the full stop and the comma are matched by size and no longer by where they stand in the box, which lifts their character accuracy on the tuning pages from 77 to 98 percent, and classes the corpus never showed carry a cost.
