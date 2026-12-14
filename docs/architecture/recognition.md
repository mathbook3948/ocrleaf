# Character recognition

Decides how one glyph image becomes a ranked list of characters, and how the templates it matches against are made.

## Background

Recognition must work with no trained model, in a small and bounded memory, and give the same result on every platform. Characters are matched against templates computed from openly licensed fonts, so adding a script means adding fonts and rerunning one tool.

## Decisions

- A glyph is cropped to its ink in the deskewed frame by sampling the packed page along the skew angle, never from an axis-aligned crop of a skewed page.
- The crop is fitted into a 32 by 32 image keeping its aspect ratio, so size is not a feature and a narrow glyph stays narrow.
- The feature is the 8-direction gradient feature: the gradient of the smoothed image is split between its two nearest of eight directions, each direction plane is sampled with a Gaussian on an 8 by 8 grid, and the 512 values are square-rooted and scaled to unit length.
- The features of every template sample are projected by linear discriminant analysis to 160 dimensions, and a class is the mean of its projected samples.
- Matching is nearest class centroid, where a coarse pass over the first 32 dimensions of every class keeps the 50 closest and the full 160 dimensions rank those.
- Feature extraction and matching use integer arithmetic only, and the projection and centroids are quantized to 8 bits, so the same glyph gives the same bits on every platform.
- The templates are one binary file embedded in the crate, parsed in place without copying, and a glyph needs only a fixed work area and no allocation of its own.
- The file holds the character list, the projection, the centroids, and for each class its height, width, and vertical offset from the baseline relative to the em.
- A line context holds the em and baseline of the line, and a candidate whose class shape disagrees with the observed ink box gets a penalty that separates o from O and the comma from the apostrophe.
- The line context is estimated from the glyphs of the line by choosing the em and baseline that the best few candidates of the sampled glyphs agree with most.
- Rare look-alikes, such as fullwidth Latin letters and digits, carry a fixed prior penalty.
- The character set is every Hangul syllable, the hanzi of GB 2312, Big5, and JIS X 0208, kana, ASCII, and common punctuation and symbols, built from pinned mapping tables.
- Template fonts are listed with their hashes in `crates/xtask/templates/fonts.tsv`, and a test keeps them disjoint from the evaluation fonts by path, hash, and family.
- Each font is rendered at several sizes with seeded blur, threshold, rotation, erosion, and dilation, so that templates match binarized scans.
- `mise run templates` rebuilds the file by hand and commits the result, and CI checks only that the file parses and that the accuracy floors hold.
- The feature code is shared with the template builder through a `build` feature of the engine crate, which is off by default and adds no public item to the default API.

## Open

- Fullwidth punctuation and its ASCII forms cannot be told apart by one glyph, and wait for the script of the neighbouring glyphs.
- Kana without a script context is the weakest class, and wants a character bigram table.
