# Page pipeline

Decides how a page image becomes text lines before any character is recognized.

## Background

A page is read in stages that each hold less than the whole page in memory and do work linear in its size. The stages before recognition find ink, glyph-sized components, the skew of the text, and the lines with their reading order.

## Decisions

- Rows stream in and the whole gray page is never held.
- Every page is normalized to 300 dpi while the rows stream, so the later stages and the templates see one scale, and the scale is kept to map boxes back to input pixels.
- Every page below 300 dpi is enlarged, even one near it, under a Lanczos window of three lobes and not by blending neighbours, so the gap between two blurred letters keeps its contrast into binarization.
- A page from 200 dpi up that would pass the size limit once enlarged is read at its own resolution and not refused, since a poorer reading serves better than none.
- Binarization is Sauvola's local threshold over a band of rows, capped at the local mean minus one deviation so strokes do not grow a halo.
- Binarization, skew, and the frame turns use integer arithmetic only, so the same input gives the same result on every platform.
- Components are found from runs in one pass with 8-connectivity, keeping only a box, a pixel count, and an edge count each, so memory follows the page width.
- Components are judged by scale-free ratios of their pixels, box, and edge count, so a letter, a bar, a solid mark, and a thin wire are told apart at any resolution.
- Underlines, borders, grids, halftone, texture, chart bars, and drawings are split out as non-text and never read, and a lone stroke or glyph is read wherever no drawing crowds it.
- A long line vouches for the text around it by its words above the default confidence floor and never by the floor a caller sets, so that option filters words and leaves the judgement of texture alone.
- The lines around a line are the ones in a window centered on it and never the ones that share the cells of a grid with it, so the judgement of a line does not turn on where the page starts.
- Poor lines of one size are kept as a damaged page unless most of them run through another line, which the lines of a text never do and the blobs of a texture do.
- A short line that matches well stands as text by itself only when its glyphs match in sum as much as a long line at the default confidence floor, so a caption under a photograph is kept and a few glyphs that match by chance in the middle of a texture are dropped with it.
- Skew is the projection profile of the bottom centers of glyph-sized components, voted by letters alone when the page has enough of them.
- The page is never rotated, and the skew angle defines a frame that components, lines, and rules are turned into mathematically.
- Rules are found inside line art in the deskewed frame and traced on the packed page for their true extent.
- Lines are grown in the deskewed frame by vertical overlap, a gap limit relative to the typical glyph height, and rules across the gap, and are never grown across a union far taller than a glyph, so a crest or a logotype cannot chain lines into one block.
- Two short groups stacked over the same columns join into one line, so a short Hangul line whose syllables all carry a final does not split into two.
- Each of the two groups is shorter than a glyph unless they reach into each other's rows, which two lines do not and the finals under a bold syllable with a long vowel do.
- The orientation is judged on lines grouped without that join, since the join also rebuilds sideways glyphs from their strokes.
- Lines are ordered by a recursive XY cut, columns first, then bands, then left to right, with a fixed depth bound so work stays linear.
- A column cut needs white gaps that no horizontal rule spans, so a table of short cells reads row by row and text columns read column by column.
- A short flat stroke just under a line joins it as an underscore only when no glyph stands over it, since a glyph over it makes it an underline.
- A blank as long as a rule parts a rule in two, so a merged cell is told from a break of a faint scan.
- Cells of a ruled table with no rule between them are one merged cell, and its text stands in the first row and column it covers, with the other cells empty, since a table of plain rows has no place for a span.
- A table is found in the deskewed frame after the page is read, from a stack of rules or from a run of rows of cells that the reading order takes side by side.
- Every stage type is crate-internal, and work is counted by a crate-internal counter that tests use to check linear growth.

## Open

- A table without rules whose cells the reading order takes column by column, as it does when its columns are far apart, is not rebuilt.
- Two ruled tables of the same width with only text between them make one stack, and when that text crosses the columns neither is rebuilt.
- A cell whose first column wraps onto a second line in a table without rules across the lines starts a new row there.
