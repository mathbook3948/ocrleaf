# Page decoding

Decides how the glyphs of a text line become text, with the line cut into pieces, a language model, and the spaces between words.

## Background

Characters touch, break into pieces, and stand beside noise, so one glyph image per character cannot be assumed. A line is therefore read as the best path through a lattice of possible cuts, scored by the recognizer, the geometry of the line, and a character bigram table.

## Decisions

- A line is cut in its deskewed frame, by looking up the page through the frame and never by turning pixels.
- The columns of a line that hold ink form runs, which joins every part that overlaps another horizontally, such as the pieces of a Hangul syllable and the dot of an i, and runs of ink too small to be a glyph are dropped.
- A run wider than a fraction of the line height is cut again at the valleys of its vertical projection, and a cut is accepted only when the valley is deeper than a fraction of the lower of the two peaks beside it, with a stricter fraction for runs narrower than a character.
- A valley whose columns each hold one stroke is cut at the right end of that stroke, while it stays within one and a half times the valley's lowest ink, a bound chosen on the tuning pages that keeps a stroke as thin as the valley and stops where the next letter's body begins, since a thin stroke that joins two letters is far more often the reach of the left one, such as the arm of r or the bar of f and t, and a cut in its middle leaves a stub that spoils the letter on the right.
- A valley with a stroke above and below, such as the inside of o, is still cut at its middle, so that round letters split the same way whichever way up the page is read.
- A run of up to three line heights is also cut between its glyph-sized connected pieces of ink that share no more than a quarter of the narrower one's columns, at the middle of what they share, so that a kerned pair such as AW or AV, whose slants leave no empty column between the letters, still gets a cut.
- The pieces of a run are found on a grid of at most 64 rows, which bounds the memory of a line whatever its size.
- A piece counts as a letter when it is at least two fifths of the line height tall, which takes in an x-height letter and leaves out dots, commas, and accents, and only runs of up to three line heights are labelled, since a longer run is underlined or touching text that no cut between pieces would read.
- Two letter pieces that do not share a column but are joined by a smaller piece, such as x-y joined by its hyphen, are cut at the middle of the gap between them.
- A piece that only a cut between kerned letters made is flagged like one of a forced cut, so that a line read without joins, and the glyphs that choose the orientation of a page, never read half a sideways character.
- A run wider than the widest edge is always cut at the lowest point of its projection, since no edge could read it, and in a line where fewer than a tenth of the pieces are broad, which is a line of narrow letters, a run wider than half the line height is cut too, so that touching letters get a cut for the lattice to use or join again.
- A piece that only such a cut made is flagged, and a line read without joins keeps the flagged piece with the one before it, so that a line that skips the lattice never reads half a letter.
- The pieces are primitive segments, and the nodes of the lattice are the cut positions between them.
- An edge is a run of one to five consecutive primitives that is not wider than a character and holds no gap wider than a stroke gap, and every single primitive is an edge, so every line has a path.
- Every edge is recognized by cropping its ink in the deskewed frame with the vertical extent of its primitives.
- An edge of several primitives whose crop sets aside the whole of its first or last primitive as a neighbour's ink is not a glyph, so that it cannot read as the shorter glyph and swallow that primitive unread.
- Every page starts with a fresh budget of edges, so that what a page reads never depends on the pages read before it.
- A line takes every edge of its lattice while it stays within a few edges per primitive and the budget holds, and otherwise takes one edge per primitive, so that a noisy line costs bounded time and never starves the lines below it.
- A line of more primitives than a window is decoded in overlapping windows whose readings are joined at a character boundary that both share in the overlap, so that the memory of a line is bounded by the window and not by the width of the page.
- A line that the page budget cannot cover is read by shape alone, one primitive at a time in chunks with the context of its chunk, so that every line with ink yields text and no page is cut short.
- An edge either holds one of its best candidates, which costs its distance and the penalty of the line context, or it is noise, which costs the rejection threshold for every primitive it spans, so that a run of unreadable primitives never beats the characters inside it.
- A candidate whose distance is above the rejection threshold is never taken.
- An ASCII letter or digit is never taken from an edge that holds an empty column, since such a character is one piece across its width in every font, so that two narrow letters a column apart, such as r and n, do not read as one wide letter such as m.
- A line read by shape alone and the orientation of a page accept a glyph by a fixed distance, which does not move with the weight of the beam search.
- A line read by shape alone judges each glyph by the distance under which confidence is judged, against the em and baseline the calibration found, so that a new choice of the size weights of the templates neither lets broken pieces of letters through nor drops glyphs.
- A candidate adds a cost for every primitive its edge holds beyond the first, unless it is a Hangul syllable, since the sum of the distances of several correct letters grows with their number and would otherwise lose to one wrong glyph over all of them.
- A candidate adds a cost for the script of its class, from how many characters of each of the voting kinds the first path of its line holds and from the characters of the lines already read on the page, scaled to a mass of about half a line, so that a cell of a few glyphs follows the script of its page, and a line of fewer than three characters is placed by its page alone, and a line of Latin text does not read a pair of letters as a Han character.
- A candidate of a class that the corpus never showed adds a cost of its own, which is a weight of the decoder, since the unigram cost saturates for such a class while a wrong glyph over two touching letters can still look close.
- The geometry of an edge adds a fixed cost per edge, a cost for each inner gap by its squared size over the squared line height, and a cost for being wider than a character.
- A first path through the lattice by shape alone gives the line context, which is the em and baseline estimated from the glyphs of that path, and the gaps from which the word gap is found.
- The final reading is a beam search over the lattice whose states are the last character, so that the language model sees the pair it scores.
- The language model is a table of bigram costs over the classes and a space token, and the weight of its costs is chosen with the other decoding weights.
- The table is hashed, stores four bits of cost and four bits of fingerprint per cell, and a pair it does not hold costs the unigram cost of the second token plus a backoff of the first token.
- The cost of a stored pair is discounted from its count and the backoff of a token is the probability left over by its stored pairs, so that a pair the corpus never showed is not ruled out.
- The table is built from public statutes and court texts in Korean, Chinese, and Japanese and from public domain books in English, each language weighted to the same mass so that no language drowns the others.
- Traditional Chinese has no corpus of its own, so every Chinese line that holds a character with a traditional variant is counted a second time with its characters replaced by the first traditional variant of a pinned conversion table, and the two copies share the mass of the language.
- The corpus is read from pinned files with pinned hashes, only counts are kept, and the raw text is never committed.
- No line of any evaluation page is in the language model corpus.
- The weights of the decoder and of the recognizer are chosen together by one deterministic coordinate search over fixed grids, which reads the tuning pages of the clean, scan, and 150 dpi profiles the way the public reader does, once with the language model and once without, and lowers the mean over both readings of four fifths character error rate and one fifth word error, and ties keep the earlier value.
- Both readings count, since a weight that only the language model makes up for leaves worse a caller who turns the model off.
- The decoding weights live in the bigram file, and rebuilding the language model keeps them.
- Word gaps are found from the gaps between the characters of the first path by a two-class threshold on the logarithm of the gaps, with every gap capped near a character height, so that a dropped character cannot pull the threshold up.
- Gaps are measured against the height of the line without its oversize glyphs, so that a circled number or a tall bracket beside smaller text does not make every gap of its line look narrow.
- An oversize glyph is more than a quarter taller than the usual glyph of the line and reaches past the middle top and the middle bottom of the line's glyphs both, so that a circled number, about half again as tall as the text, is left out, while a Latin ascender or descender, which reaches out on one side only, keeps the band of its line even where few letters have one.
- The cap on a gap never falls under the least word gap, so that a line a pixel or two tall still has a range and no clamp of the gaps can invert.
- Gaps under the typical gap of the line count as that typical gap, which is the sixty-fifth percentile of the gaps under the larger of the least word gap and half the widest gap, never below a ninth of the line height nor above the least word gap, so that spaces never lift it and a line with no such gap still has one, so that touching letters and letters apart by a stroke make no group of their own and a line with few spaces still splits at them.
- Lines whose gaps do not fall into two clearly different groups get no spaces unless every gap is as wide as the fallback gap, which spaces the line at every gap, so that digits typed with spaces keep them.
- A mark whose ink is under half the height of the two digits beside it gives no evidence for the word gap, since a comma or a point leaves room around its small ink that says nothing about spaces.
- Two digits are spaced across a gap as any two characters are, except that a gap under 70% of the mean word gap of the other characters of the line is no space, that a line whose digit steps break their own pitch, or whose digit pairs mostly sit closer than that share, or whose widest digit leaves less than that share of the pitch unfilled, without any step breaking it, has every pair at that pitch kept unspaced, and a line of three or more digits alone is judged by the same share of the mean word gap of the lines of the page, in thousandths of a line height, and has no word gap when the page shows none or when the line is two digits, since digits stand on a fixed advance and a narrow one such as 1 leaves a gap that is wide for the line height and ordinary for its advance.
- A digit that follows another digit at the digit pitch of the line, such as 2 in 12 before 일 in 12일, is measured from the edge of its advance to the character of another kind after it and not from its ink, since that step shows it sits in the middle of a fixed advance whose ink alone leaves a gap that looks like a word gap, and a digit with no such neighbour, such as the 1 of 제 1 조, is measured from its ink.
- A line of digits alone that is read before the page has shown a word gap is read again after the last line, so that a row such as 1 2 3 4 5 is spaced whatever its place on the page.
- Characters are of eight kinds by Unicode block, which are Hangul, ideographic, full-width letter, full-width digit, ASCII letter, ASCII digit, Latin, and neutral, where ideographic holds Han, kana, CJK symbols, and the other full-width forms, and a letter of either form is scored as a Latin letter and a digit of either form as neutral, so that a twin keeps its letter or digit kind in the script costs of a line and a page and in the language model.
- The gap between two Hangul syllables is measured from center to center minus the pitch of the line, which is the low percentile of those distances, since syllables stand on a fixed pitch whatever their ink, and every other gap is measured between the ink.
- A letter or digit has the shape of its twin of the other form, so whether a run of them stands on the full-width grid is decided once for the whole run from the steps between the centers of its glyphs and the share of a cell its ink fills, and it changes only the word gap evidence of the first reading and the final form of the run.
- A run stands on the grid when it has three glyphs or two beside an ideograph on the cell pitch, every step between its glyphs is within 8% of the cell pitch of the syllables and ideographs of its line or within 12% of the line height when the line has fewer than two such steps, and at least half of its glyphs fill 46% of the pitch for letters or 41% for digits.
- The final reading puts a run that stands on the grid into the full-width forms and any other run into the ASCII forms, whole, since the page shows one form and the run is then joined like the ideographic characters beside it.
- Gaps between two ideographic characters give no evidence for the word gap, and two of them are spaced only across a gap as wide as a full-width space, where the language model decides.
- A space is put where a gap that is long for the threshold and the language model agree, and the cost of a gap that disagrees with the threshold grows with its distance from it.
- The language model can be turned off, which leaves the recognizer, the geometry, and the word gap.
- The orientation of a page is one of four quarter turns, decided by recognizing a few glyphs of the longest lines in each, where every glyph slot of the fixed sample that an orientation cannot fill costs as much as noise, and the one whose glyphs match their templates best wins, with the upright page kept unless another beats it by a margin and also matches more glyphs closely or by a wide margin, and clearly better than noise.
- A quarter turn is a turn of the way the page is looked up and of the component boxes, never of the pixels, and rules are traced on the pixels of the page itself, which the line stages see only on the upright page.
- The component boxes of a turned page are turned back, put in the order of an upright page, and measured against the turned page's own width and height, so that a page turned by a quarter or a half reads exactly like the upright one.
- The bigram file is parsed through one validating gate that refuses a file with a wrong size, a number out of range, or a character list other than that of the templates in use.
- The page reader is crate-internal, and the public API is decided in the public API doc.
- Only a line with an ideographic character or syllable on it has a full-width grid, so a number alone in a table cell keeps its ASCII forms.

## Open

- A justified Japanese line whose pitch is stretched past 112% of its height has its full-width runs read in the ASCII forms with spaces.
- A run of spaced half-width letters whose advance with the space equals the cell pitch of its line and whose ink fills like a full-width glyph is read in the full-width forms.
- A line of full-width letters or digits with no ideograph or syllable on it has no grid to stand on and is read in the ASCII forms.
- The 70% of the mean word gap and the step of 120% of the lowest quartile of the digit steps are constants set from rendered probes in four fonts at three resolutions and not yet from the tuning pages.
- A pair of narrow letters such as i and l is judged against the line height, so an isolated `ill` can be spaced.
- A page that is truly turned but whose strokes are too broken to match any glyph closely is read upright, since noise must never turn an upright page.
- A page turned a quarter turn loses the cell separation of its table rules, since rules are traced only on the upright page.
- Fullwidth digits and punctuation cannot be told from their ASCII forms by shape, and the language model only helps when the neighbours settle it.
- The weights are chosen on tuning pages set in the evaluation fonts, so only new text and new layouts keep the held-out pages, set in the same fonts, apart from them.
- The committed weights still come from the earlier searches, which scored single glyphs and pages of the held-out template fonts; a search over six profiles of the tuning pages lowers the error with the language model on every profile, but reads clean pages worse without it, drops punctuation on pages turned two degrees below its floor, and loses a kana beside a number in Japanese at 300 dpi, so new weights wait for those causes to be fixed.
- The conversion takes the first variant of a character, so a character with several traditional forms, such as one that stands for two words, counts for one of them only.
