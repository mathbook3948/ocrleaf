# Character recognition

Decides how one glyph image becomes a ranked list of characters, and how the templates it matches against are made.

## Background

Recognition must work with no trained model, in a small and bounded memory, and give the same result on every platform. Characters are matched against templates computed from openly licensed fonts, so adding a script means adding fonts and rerunning one tool.

## Decisions

- A glyph is cropped to its ink in the deskewed frame by sampling the packed page along the skew angle, never from an axis-aligned crop of a skewed page.
- Where the tilt moves a row by a pixel or more across a glyph, a frame pixel is ink when the page pixel under its center is ink or when at least half of it lies on ink, since the nearest pixel alone leaves steps along every stroke that push a small glyph away from its class, while taking ink away where less than half is covered erases dots and thin strokes.
- A glyph of such a page that is no larger than the square its features are measured in is cut at twice the resolution, each fine pixel ink when at least half of it lies on ink, since a small glyph cut pixel for pixel has its pixels repeated up to that square and the steps of the tilt grow with them.
- The crop is fitted into a fixed square keeping its aspect ratio, so size is not a feature, and size and position are judged separately against the line.
- The feature is Liu's 8-direction gradient feature, projected by linear discriminant analysis, and a class is the mean of its projected samples.
- Matching is nearest class centroid, with a coarse pass on the leading dimensions to prune before the full ranking.
- A Hangul syllable or a kana that the template fonts draw in both a serif and a sans-serif style holds one centroid over all of its drawings and one more for the serif style, since the mean over all fonts stands near the sans-serif majority and away from a serif page.
- A line is read under the serif centroids only when its glyphs sit nearer to them than to the merged ones by more than the spread among those glyphs, so a short line or a line in a script without style centroids keeps the merged ones, and a long line changes on a small lean that all of its glyphs share.
- The style is chosen for a whole line and never glyph by glyph, since the nearest of several centroids would favour the classes that hold several over the ones that hold one.
- The projection is fitted on whole classes and each style is only placed in it, so no dimension is spent on telling one style from another.
- The style of a template font is a column of the font list.
- Every glyph is also ranked in full against every small mark, since small or blurred ink carries too little shape for the coarse pass to keep a point or a comma.
- Feature extraction and matching use integer arithmetic only, with the projection and centroids quantized to 8 bits, so the same glyph gives the same bits on every platform.
- The templates are one binary file embedded in the crate and parsed in place, and parsing is the only gate between the file and the matcher, so a damaged file is refused and never panics or misreads.
- The embedded files pass their gates once in a process, and every read shares the parsed views, which hold no heap.
- A line context holds the em and baseline of the line, estimated from what the best candidates of every glyph agree on, and a candidate whose class shape disagrees with the ink box gets a penalty, which separates o from O and the comma from the apostrophe.
- The penalty grows with the square of the disagreement and has no ceiling short of its number range, since under a ceiling a class far from the ink box in size or place paid no more than one a little off and took the glyph on shape alone.
- A full-width mark, such as the ideographic comma or full stop, is measured on a page of traditional Chinese against its shape in the fonts that set it in the middle of its cell, and on every other page against its shape over all fonts, since a mean of a corner and the middle fits neither and a mark in the middle was read as a dot or a ring.
- Every other page keeps the mean over all fonts and not the corner shape alone, since the corner shape of a full-width comma ties with the ASCII comma and numbers such as 18,000 were read with a full-width one.
- A page is of traditional Chinese when ideographic characters are the kind it has shown most and it has shown more characters of Big5 than of GB 2312 and no fewer than of Japanese, since a Han character read from noise on a page of letters would otherwise decide, and nearly every traditional character is a Japanese one too and only kana or a character that Japanese alone writes tells the two apart.
- A font sets its marks in the middle when its ideographic full stop stands nearer the middle of a character that fills its cell than the baseline, so the template builder finds those fonts by their own drawing and no list names them.
- The candidate that the shape alone ranks first always stays among the decoder's candidates, so a font that sets a glyph larger than the template fonts do cannot hide it from the language model.
- Rare look-alikes, such as fullwidth Latin letters and digits, carry a prior penalty.
- A Hangul jamo outside a syllable is a rare class too, since a piece of a syllable or a blurred letter has the shape of one.
- The confidence of a jamo leaves the prior of a rare class out, since the decoder gives the prior back to a jamo that stands apart from words and a word of one jamo would otherwise fall under the bar of a sure reading.
- A mathematical operator is a rare class as a jamo is, and its confidence leaves the prior out the same way.
- The Han character `一` and the long vowel mark `ー` are one stroke in a gothic face, so on a line set in cells the two rank one step apart at the distance of the nearer one and the language model chooses between them.
- A line that is not set in cells keeps the two apart, since an arrow of a Korean page took the long vowel mark at the distance of the Han character.
- The two share the judged distance and not the shape distance alone, since the shape of one with the size penalty of the other is a score that neither class earned, and it read an arrow as the long vowel mark.
- The hyphen and the en dash U+2013 are one stroke at two lengths, and the hyphen of some faces is as long as the en dash of others, so off a line set in cells the two rank one step apart at the distance of the nearer one and the language model chooses between them.
- The length of the stroke against the digits of its line does not settle the two, since the hyphen of a face such as Nanum Myeongjo is wider than its digits, and a rule on that length read the hyphens of such a page as en dashes.
- After a digit the two dashes keep the distances of their own shapes, through a stroke read in several pieces as well, since the en dash of a range of pages and the hyphen of a number such as 555-0142 stand in the same place and the corpus holds no en dash, so the model would read every range with a hyphen.
- A number written in three parts or more with a dash between them, such as a telephone number or a date, is no range, so on a line that holds one the language model chooses after a digit as well.
- A letter, or a gap wider than every gap beside the dashes of the number so far that is not between two digits, ends such a number, so ranges listed after commas are no number in three parts.
- Forbidding the farther dash after a digit, in place of its own distance, was measured and left out, since the model then read another dash such as U+2010 or read the digit after it as a letter.
- An en dash after a letter is so read as a hyphen wherever the corpus shows none in its place, which costs less than a hyphen read as an en dash inside an address or a compound word.
- An asterisk is judged by the raised place of the template fonts or by the middle of a syllable cell, which runs from 0.12 em under the baseline to 0.88 em over it, whichever is nearer, since Korean fonts set it in the middle and it was turned away there by its place alone.
- The capital `I` and the small `l` are one stem in a sans face, so on a line that is not set in cells the capital ranks one step behind a small `l` that leads the candidates, since the nearer template took `Items` as `ltems` against the language model.
- A capital `I` that leads keeps its lead, since the language model leans to the small letter and read `GCl` for a column name in capitals.
- The two stay apart where another class leads the candidates, since a blurred `f` otherwise read as the small `l` at the distance of the capital, such as `alter` for `after`.
- Look-alike Hangul, kana, Han, and CJK symbol pairs, one stroke apart as 통 and 동 are or one bend apart as く and the left angle bracket are, get a discriminant direction of their own, kept only when it beats the class means with each template font left out in turn, and its verdict is a margin the language model can overrule only when it is narrow.
- A syllable, a kana, or a CJK symbol is paired with its six nearest look-alikes and a Han character with its two nearest, since pairs with farther ones no longer change what the pages read.
- Letters, digits, and geometric shapes take no pairs, since their look-alikes are told by size and position, which a direction in the shape space does not hold.
- A weight of a pair direction is stored in four bits, since the directions read the same with them as with a byte each and a pair then takes half the room.
- The package job fails a packed crate at the size limit of the registry, so a rebuild of the data cannot pass it unseen.
- The nearest class is judged against every class of its shortlist that it shares a pair with, and one that wins its pair takes the lead, so a look-alike that a third class edges out of second place still meets its pair.
- A class that loses its pair is set no nearer than the verdict puts it and is never drawn nearer than its own distance, so a verdict cannot hand the language model a strong rival that the templates did not see.
- A kana and its small form are never a pair, since they share one drawing and are told by size, which a direction in the shape space does not hold.
- A kana and its voiced or semi-voiced form may be a pair, since the voicing mark is a difference of shape and scans read better with those pairs than without.
- The pairs are a second embedded file built from the committed templates, so a template rebuild needs a pair rebuild and a change of the weights does not.
- The character set is every Hangul syllable, the hanzi of GB 2312, Big5, and JIS X 0208, kana, ASCII, and common punctuation and symbols, built from pinned mapping tables.
- Template fonts never share a design family with an evaluation font, which a test checks.
- A fixed set of template fonts is held out, and the harvest design is judged only by the accuracy on them with templates fitted from the other fonts, never on evaluation pages.
- The final templates are fitted on all fonts, the held-out ones included, so no font is lost.
- Templates come from font renders with seeded degradations and from small-print pages binarized by the engine itself, so they carry the stroke thickening and touching neighbours of real scans.
- A change of the harvest design is made only when it raises the held-out mean by more than its noise.
- The weights of the line context, the prior, and the calibration are chosen by `mise run tune` together with the decoding weights, never by hand.
- `mise run styles` rebuilds only the centroids by style inside the committed projection, so a change of them moves no merged centroid and needs no pair rebuild.
- `mise run templates` rebuilds the file by hand, and CI checks only that it parses and that the accuracy floors hold.
- The feature code is shared with the template builder through a `build` feature that is off by default and adds no public item.

## Open

- Fullwidth punctuation and its ASCII forms cannot be told apart by one glyph, and wait for the script of the neighbouring glyphs.
- The harvest design is checked on held-out lines of ordinary sizes only, so very small and large print wait for real scans.
- Letters, digits, marks, and Han characters hold one centroid each, as centroids by style read letters better on turned pages and worse on clean ones.
- Look-alike pairs cover Hangul, kana, and CJK symbols only, as pairs that only size and position tell apart, such as l and I, would need the line context in the pair verdict.
