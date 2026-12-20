# Page pipeline

Decides how a page image becomes text lines before any character is recognized.

## Background

A page is read in stages that each hold less than the whole page in memory and do work linear in its size. The stages before recognition find ink, glyph-sized components, the skew of the text, and the lines with their reading order.

## Decisions

- Rows of 8-bit gray arrive one at a time with the page width, height, and dpi, and the whole gray page is never held.
- Resolution is normalized while the rows stream: above 300 dpi the rows are averaged down by area, below 200 dpi they are enlarged to 300 dpi with bilinear interpolation whose step is the fixed-point ratio of the resolutions, a page between 200 and 300 dpi passes through, and the scale is kept so boxes map back to input pixels.
- Binarization is Sauvola's local threshold with sums and sums of squares of columns over a band of rows, so memory follows the window and not the page.
- The threshold is also capped at the local mean minus one deviation, so that the ink edge stays near the middle of the gray ramp and strokes do not grow a halo.
- Binarization uses integer arithmetic only, so the same input gives the same bits on every platform.
- The binarized page is packed 1-bit rows of 64-bit words, where a set bit is ink.
- Components are found from runs in one pass over the rows with 8-connectivity, and each component keeps only its box, its pixel count, and its count of ink edges.
- A component label lives only while its component touches the previous row and is then reused, so memory follows the page width, specks are dropped when they close, and the extraction keeps only the largest components when a page has more than a cap, and the page reader keeps the largest components that its component limit and the memory left allow and fails a page only when not even that fits the memory limit.
- Specks are dropped, and long thin or sparse components, such as underlines, borders, boxes around a word, and whole table grids, are split out as line art and never read as text.
- Each component is judged by scale-free ratios of its pixels, its box, and its count of ink edges, so a letter, a bar, a solid mark, and a thin wire are told apart at any resolution.
- A group whose pieces are ragged and average under two percent of a glyph's area is texture, such as the edge of a photographed page or paper grain, and is never a line, however many pieces it has.
- Components whose pixels meet only at corners, as in halftone, are dropped, and long thin wires that are not rules, such as roads and contours, are never grouped or counted as rules and are kept as drawing.
- A group that holds a letter is text, and a group without one is text when its strokes outnumber its marks, it is as tall as a line, and the marks and drawing within seven line heights of it do not outnumber the letter groups there by more than one.
- A lone stroke or glyph without a hole is read wherever no drawing crowds it, so a Chinese character, a Hangul syllable, or a word of l and i reads as it does on a plain page.
- Three or more lone solid strokes that share one edge and one width or height, such as the bars of a chart or the pieces of an axis between them, are never lines, however tall they are.
- After a page is read, a line of few glyphs that match their templates poorly, or of a single glyph, is texture when the lines within seven line heights are mostly such lines whose heights vary a good deal, and it is dropped whatever the confidence threshold is.
- Skew is voted by letters alone when the page has enough of them.
- Rules are found inside line art in the deskewed frame by counting ink along rows and columns without the ink of the text inside, and each candidate is traced on the packed page for its true extent.
- Skew is the projection profile method: the bottom centers of glyph-sized components are projected for each candidate angle, and the sharpest profile wins, searched within 45 degrees.
- Sine and cosine come from an integer Taylor series, and never from float functions, so skew is bit-identical across platforms.
- The page is never rotated, and the skew angle defines a frame that components, lines, and rules are turned into mathematically.
- Lines are grown in the deskewed frame by vertical overlap, a gap limit relative to the typical glyph height, and rules across the gap, which keeps pieces of one syllable together and cells apart.
- Two groups stacked with a small gap over the same columns, each between a quarter and four fifths of the typical glyph height and together no taller than five fourths of it, are one line, since a short line whose Hangul syllables all carry a final consonant, such as 주소 or 항목 in a table cell, has no syllable that spans both its upper parts and its finals and would split into two lines, while a speck under a line, smaller than any final, must not chain a texture into lines several glyphs tall.
- The orientation is judged on lines grouped without joining stacked halves, and the lines of the chosen orientation are grouped again with them joined, since the join also rebuilds sideways glyphs from their strokes and turned a scanned Japanese page sideways when it was used there.
- When the typical glyph height is measured from the page, lines are never grown across a union taller than two and a half glyph heights, and a word of at least two letters never joins a block taller than one and a half glyph heights and more than three times its own height, so that a crest or a logotype beside small text cannot chain its lines into one block.
- Pieces of one glyph that stack or sit apart, such as a radical, a stop, or the two halves of a lone character, join when the cluster stays within one and a half glyph heights.
- Lines are ordered by a recursive cut: columns first, then bands from top to bottom, then left to right, and a cut that nests deeper than a fixed depth reads the rest row by row, so that work stays linear on a layout built to peel one block per cut.
- A column cut needs white gaps that no horizontal rule spans, at least two lines in each column, and gaps no wider than half the narrower column, so that a table of short cells reads row by row and text columns read column by column.
- Consecutive bands that form such columns together are kept in one section before the cut, so that a heading across the page cannot split the columns below it into rows.
- Each line is reported as its box in the deskewed frame and as the axis-aligned box of its corners turned back to input pixels.
- A table is a stack of at least two rules along the lines, each overlapping the next by half the shorter, whose lines fall into at least two columns and two rows, found in the deskewed frame after the page is read, so a turned or skewed table is found like an upright one.
- Columns are cut at the rules across the lines that span half the table, and in a table without them at the white gaps at least one text height wide that no word of the table crosses, when the reading order also takes at least a quarter of its lines side by side with the line before, since text set in columns between two rules is read column by column.
- Rows are cut at the rules along the lines, and inside a table without rules across the lines also where a line starts in the first column again, so that a cell that wraps stays in its row.
- A table without any rule is a run of at least three rows of cells, where a row is lines that follow one another in reading order side by side, since the reading order takes a table of short cells row by row, and its cells must fall into the white-gap columns one to a column.
- Every stage type is crate-internal, and the public API is decided in the public API doc.
- Work is counted in loop iterations by a crate-internal counter, and tests assert that four times the page costs at most five times the work.

## Open

- A table without rules whose cells the reading order takes column by column, as it does when its columns are far apart, is not rebuilt, since its cells no longer follow one another side by side.
- Two ruled tables of the same width with only text between them make one stack, and when that text crosses the columns neither is rebuilt.
- A cell whose first column wraps onto a second line in a table without rules across the lines starts a new row there.
- A quarter turn or a half turn cannot be told from the upright page before recognition, so the orientation is decided later by trying the four orientations with the recognizer.
- The 2% share of the glyph area below which a group of pieces counts as texture was chosen by a sweep of 1, 2, and 4% on the photo profile of the tuning pages.
- The ragged edge share of 190% for texture pieces was set so that the short Hangul labels of the turned tuning pages keep the misses they had before, and no eval page bounds it from the other side.
- The 85% fill of a bar is the top decile of plain strokes on the tuning pages, and the series of three bars comes from the downstream chart repro alone.
- The heights of 2.5 and 1.5 glyphs, the third of a block, and the 0.4 glyph height that stop text from chaining into art come from one downstream header repro and synthetic headers, checked only for no loss on the tuning pages.
- The 430 permille of a poorly matched line drops no line of the clean, scan, or rot5 tuning pages, and its other side comes from one downstream photo repro.
- The 12 glyph cap on a texture line sits above the longest junk line of that photo repro, and the 75% share of poorly matched neighbours comes from the same repro.
- The 30% spread of line heights sits between the 27% that damaged tuning text reaches and the 37% of the photo repro.
