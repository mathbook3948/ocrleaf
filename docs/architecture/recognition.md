# Character recognition

Decides how one glyph image becomes a ranked list of characters, and how the templates it matches against are made.

## Background

Recognition must work with no trained model, in a small and bounded memory, and give the same result on every platform. Characters are matched against templates computed from openly licensed fonts, so adding a script means adding fonts and rerunning one tool.

## Decisions

- A glyph is cropped to its ink in the deskewed frame by sampling the packed page along the skew angle, never from an axis-aligned crop of a skewed page.
- A piece of ink under a fifth of a crop's ink that enters it from outside across its left or right edge is a neighbour's, such as the hook of an f, and is left out of the crop.
- The crop is fitted into a 32 by 32 image keeping its aspect ratio, so size is not a feature and a narrow glyph stays narrow.
- The feature is the 8-direction gradient feature: the gradient of the smoothed image is split between its two nearest of eight directions, each direction plane is sampled with a Gaussian on an 8 by 8 grid, and the 512 values are square-rooted and scaled to unit length.
- The features of every template sample are projected by linear discriminant analysis to 160 dimensions, and a class is the mean of its projected samples.
- Matching is nearest class centroid, where a coarse pass over the first 32 dimensions of every class keeps the 50 closest and the full 160 dimensions rank those.
- Ink no larger than one cell of the 8 by 8 feature grid in both directions also ranks every small mark, which is any class under 40 percent of the em in both height and width, in full, since such ink carries no shape for the coarse pass to tell a point from a stroke of an ideograph, and its size and place then decide.
- Feature extraction and matching use integer arithmetic only, and the projection and centroids are quantized to 8 bits, so the same glyph gives the same bits on every platform.
- The templates are one binary file embedded in the crate, parsed in place without copying, and a glyph needs only a fixed work area and no allocation of its own.
- Parsing is the only gate between a file and the matcher: it checks every header number against the range the matcher is built for, checks that the characters are valid, strictly sorted, and unique, checks every entry of the character index against them, and uses checked arithmetic for every size, so a damaged file is refused and never panics or misreads.
- The file holds the character list, the projection, the centroids, for each class its height, width, and vertical offset from the baseline relative to the em, and the weights of the line context, the rare look-alike prior, and the calibration grid.
- A line context holds the em and baseline of the line, and a candidate whose class shape disagrees with the observed ink box gets a penalty that separates o from O and the comma from the apostrophe.
- The line context is estimated from the glyphs of the line by choosing the em and baseline that the best few candidates of every glyph agree with most, so that one glyph more or less on the first path cannot shift which glyphs are counted and move the context of the whole line.
- A small ideographic mark, which is a CJK or full-width symbol that is under 40 percent of the em in both height and width, carries an eighth of the weight for its vertical offset, since where a comma or a full stop stands in its box differs between the fonts of a script and between locales, and its size still counts in full.
- The candidate that the shape alone ranks first is always among the candidates the decoder reads, in the last of their places when the penalty ranks it lower, since a font may set a glyph taller or wider than the template fonts do, as some set the voicing mark of で above the top of て, and the penalty must not hide it from the language model.
- Rare look-alikes, such as fullwidth Latin letters and digits, carry a prior penalty, and its weight is data in the template file.
- Each Hangul syllable and its two nearest Hangul classes by centroid are look-alike pairs, since one stroke more or less, as between 통 and 동 or 치 and 지, moves a glyph less than the difference between fonts does along the directions that one global projection weighs.
- A look-alike pair is kept only when, with each template font left out in turn, the direction fitted on the other fonts reads the renders of the left-out font right more often than the nearer of the two class means does.
- A kept pair holds the discriminant direction of its two classes in the projected space, fitted on the renders of every template font with their pooled covariance shrunk toward its mean variance, quantized to 8 bits, with the score halfway between the two class means as its threshold.
- When the two nearest classes of a glyph form a kept pair, the pair decides which of them comes first, and the second lies beyond the first by the pair's margin times the ratio of the mean template distance gap to the mean margin over the pair's renders, so the language model can overrule a narrow verdict but not a clear one.
- The pairs are one more embedded file, read in place, built by `mise run pairs` from the committed templates and the template fonts, and refused next to templates with another character list or projection, so a template rebuild needs a pair rebuild and a change of the weights does not.
- The character set is every Hangul syllable, the hanzi of GB 2312, Big5, and JIS X 0208, kana, ASCII, and common punctuation and symbols, built from pinned mapping tables.
- Template fonts are listed with their hashes in `crates/xtask/templates/fonts.tsv`, and a test keeps them disjoint from the evaluation fonts by path, hash, and design family.
- A design family groups fonts that share one design under different names, so the Noto Sans CJK fonts and Source Sans count as one family and the Noto Serif CJK fonts and Source Serif as another, and a template font may not share a design family with an evaluation font.
- The weights of the line context, the rare look-alike prior, and the calibration grid are chosen by `mise run tune` together with the decoding weights, never by hand and never on a held-out page, and the committed ones still come from the earlier search on the held-out template fonts until a new search replaces them.
- A fixed, listed set of template fonts is held out, which is one Korean, one Chinese, one Japanese, and two Latin fonts, marked in the split column of `fonts.tsv`.
- The builder measures the harvest design on the held-out fonts: it fits templates from the other fonts only, lays out lines in the held-out fonts with the code that generates the evaluation pages, degrades them with the clean, scan, and 150 dpi profiles, and recognizes them with the engine under the committed weights.
- The final templates are fitted on all fonts, the held-out ones included, so no font is lost, and rebuilding them keeps the weights of the committed file.
- The evaluation pages are used only for the final report and the floor assertions, never to choose a parameter or a part of the harvest design.
- Each font is rendered at several sizes with seeded blur, threshold, rotation, erosion, and dilation, so that templates match binarized scans.
- The engine rescales every page to 300 dpi, so the template sizes are sizes after rescaling, and a small print on a low resolution scan reaches the recognizer as a blurred glyph of an ordinary size.
- Latin, digits, symbols, and kana are also learned from glyphs that the engine itself binarizes: pages of every template font are laid out at small point sizes, degraded with the clean, scan, 150 dpi, and rotated profiles, binarized by the engine, and the glyphs are cut by their ground truth boxes, so the templates carry the stroke thickening, closed eyes, and touching neighbours of real small print.
- The lines of the held-out fonts are laid out at 8.5 and 11 points, so small print takes part in the measurement.
- The harvest design is judged only by the held-out measurement: the mean over every held-out group of the accuracy with line context under the committed weights, with the templates fitted from the other fonts over the whole character set.
- Harvesting engine-binarized pages at all is kept, as the held-out mean falls without it, mostly on the Latin groups.
- Harvesting at 7, 8, 9.5, and 11 points is kept, as the held-out mean is lower with 11 points alone, and leaving out the 7 points does not raise it.
- Four repeats of each character per page are kept, as the held-out mean is not higher with one repeat, and more than four do not fit a page at 7 points.
- Kana is harvested, as the Japanese held-out groups, the only ones that hold kana, gain from it, and the held-out mean as a whole does not move.
- Glyph renders are drawn at 24, 32, and 48 pixels as adding 16 and 20 pixels does not move the held-out mean beyond its noise, helps one Chinese font, and hurts the Latin groups.
- A change of the harvest design is made only when it raises the held-out mean by more than its noise, and the settings that compare designs start with `OCRLEAF_`, report on the held-out groups only, and never write the committed file.
- `mise run templates` rebuilds the file by hand and commits the result, and CI checks only that the file parses and that the accuracy floors hold.
- The feature code is shared with the template builder through a `build` feature of the engine crate, which is off by default and adds no public item to the default API.

## Open

- Fullwidth punctuation and its ASCII forms cannot be told apart by one glyph, and wait for the script of the neighbouring glyphs.
- The harvest design is checked on held-out lines of 8.5 and 11 points only, so the 7 point size and sizes above 11 points wait for real scans.
- Kana without a script context is the weakest class, and wants a character bigram table.
- Look-alike pairs cover Hangul only, as pairs that only size and position tell apart, such as l and I or a comma and its raised form, would need the line context in the pair verdict.
