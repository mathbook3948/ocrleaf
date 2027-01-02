# Changelog

All notable changes to `ocrleaf` are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html). A released section's heading is exactly `## <version>`, such as `## 0.1.0`.

## Unreleased

## 0.1.6

### Added

- A browser WebAssembly demo in `web/` with a `crates/ocrleaf-wasm` wrapper crate.

### Changed

- A page of unknown resolution whose text is small, such as a screenshot, is enlarged by the height of its text before it is read, where it was read as 300 dpi and lost letters and table columns. The web demo now leaves the resolution unknown unless one is picked.
- A cell merged over several rows or columns of a ruled table holds its whole text in its first row and column, where each of its lines went to the row it stood beside.
- `Text::rules` gives a rule that a merged cell interrupts as two rules.

### Fixed

- An underscore under the baseline, as in `ROAD_CODE`, is no longer dropped or read together with the letter beside it.
- An asterisk that a font sets in the middle of the line, as Korean fonts do at the head of a note, is no longer dropped.
- A capital such as `O`, `D`, or `T` in a name such as `ROAD_CODE` is less often read as a digit, by the width of the digits the page shows.
- The finals of a short bold Hangul line are no longer cut off, which read `순번` as `수번`.
- The pieces of one line in a table cell with a wide gap are read from left to right.

## 0.1.5

### Added

- `Options::threads` sets how many threads a read may use.

### Changed

- A read matches the glyphs of a line on every thread the machine offers, which reads a page more than twice as fast on four cores and leaves the text the same.
- A page is read in less time, since the comparison of each glyph with the templates, which takes most of a read, now takes less than half as long.
- A small image is read in a fraction of the time, since the templates built into the crate are checked once in a process and no longer before every read.
- A page is turned into black and white in about half the time, which is most of the time of a page with little text on it.

### Fixed

- A hyphen is no longer read as an en dash in a font that draws it long, such as inside `quality-team@example.org` or `02-555-0142`, since the language model now chooses between the two wherever the dash does not follow a digit, and after a digit too on a line that holds a number in three parts or more. An en dash after a letter is read as a hyphen in return.
- A rare pair of characters is less often preferred over a common one that looks alike, since the language model's table no longer holds a pair at a cost far under its own.
- A letter of another script is less often read into a word, since a few quotations in text of another language no longer make a character known to the language model.
- A number of two digits on a Korean line is no longer spaced after a narrow 1 in a font whose digits stand in wide cells.
- A line that leans by a fraction of a degree keeps its spaces, where a page of a single line could lose every one of them.
- A word broken between two lines is read as one word more often, since a line that starts afresh now pays for the end of the word above it.
- The polite endings of Korean notices and letters, such as 주세요 and 하세요, are read with the right syllables far more often, since the language model now also counts Korean text in that register.
- A pair of characters that the language model never saw is no longer charged the cost of an unrelated common pair by a chance match in the model's table, which let rare marks such as the hyphen `U+2010` win over the plain hyphen.
- A number of two digits on a Korean line is less often spaced inside, such as `1 5` for `15`, since two digits on a line that shows no digit pitch are now measured without the side bearings of their classes.
- A line of numbers between a few words, such as a phone number and opening hours, no longer loses every space when its own gaps show no word gap, since such a line now takes the word gap of its page.
- A capital `I` is less often read as a small `l` in a sans face, where the two are the same stem, such as `ltems` for `Items` or `l` for the word `I`, since the two now rank together and the characters beside them decide.
- The long vowel mark of a katakana word, such as in `コピー` or `メール`, is no longer read as the Han character `一` in a gothic face, where the two are the same stroke, since the two now rank together and the characters beside them decide.
- Korean syllables one stroke apart are told apart more often, such as 성 and 정 in 중립성 or 실 and 질 in 하실 수, since every syllable now meets its six nearest look-alikes and not only two.
- Han characters one stroke apart, such as 問 and 間, 晨 and 展, or 內 and 内, are told apart by a direction of their own, as Hangul syllables are. A weight of the pair data takes four bits and not a byte, and the embedded pair data grows from 1.8 MB to 4.5 MB.
- A blurred letter or a piece of a Hangul syllable is less often read as a jamo standing alone, such as `ㅇps` for `ops` or `Mㅇnday`, since a jamo that touches a character of a word now carries the prior of a rare character. A jamo that stands by itself, such as the label `ㄱ.` of a choice, reads as before.
- A middle dot U+00B7 between two Hangul syllables is read and no longer lost into the syllable before it, since a syllable is never read from ink that reaches past the syllable cell of its line and ends in a piece as small as a mark.
- A middle dot between katakana words, as in `コピー` and `印刷` set with a dot between them, is read as the katakana middle dot U+30FB with no space around it and no longer as the Hangul middle dot between two spaces, since the katakana dot is now a rare class only on a line of another script.
- Two letters that touch on a scan are less often read as one mathematical operator, such as `b∞n` for `been`, since such a symbol that touches a character of a word now carries the prior of a rare character.
- A comma or a full stop that a page of traditional Chinese sets in the middle of its cell is no longer read as a dot or dropped, such as `、` read as `丶`, since such a page now measures a full-width mark against the fonts that set it there. The template file stores those shapes and has a new version.
- A stroke on a Chinese page is less often read as a kana, such as `ー` for `一`, and a Japanese page tells its Han characters from their Chinese look-alikes sooner, since a kana now counts as a character that only Japanese writes.
- A voiced kana on a scan, such as ご in ごみ or ど in かどうか, keeps its voicing mark more often, since a kana and its voiced form now get a direction of their own as other look-alikes do.
- A space is no longer read after a full-width comma or full stop, or before an opening bracket, in Chinese and Japanese text. The gap between two full-width characters is now measured between their cells, and the template file stores the side bearings of every class whole.
- The first character of a Korean, Chinese, or Japanese line is read with the last character of the line just above it in view, so a word broken between two lines is no longer read as if its second part began a word.
- A short Korean line, such as the last line of a paragraph or a heading like `제1장 총강`, is no longer spaced inside a word, since a line with too few syllables to show their pitch now takes the pitch the page has shown.
- A two-digit number beside Korean syllables, such as `12일` or `제12차`, is no longer spaced inside when it is the only number of its line, since one pair of digits now shows the digit pitch of a line and a line with too few digits takes the pitch the page has shown.
- A Han character is far less often read as its look-alike of another writing system, such as `賽` for `赛` or `単` for `单` on a page of simplified Chinese, since a page now tells from the characters it has shown which of simplified Chinese, traditional Chinese, and Japanese it writes.
- A word that follows one ending in f, such as the "all" of "of all", is no longer joined to it when the hook of the f narrows the gap to that between two letters of the line.
- Fewer stray glyphs are read from a texture, such as gravel or paper grain, since the lines around a glyph are now counted in a window centered on it.
- A glyph is no longer read as a character of quite another size or place on the line, such as a tall bar for a short stroke, since the cost of such a misfit now keeps growing with its size.
- Fine print on a tilted page is read far better, since a small glyph of such a page is now cut at twice the resolution and no longer keeps the steps of the tilt at the size of its strokes.

## 0.1.4

### Added

- `Text::tables` holds the tables of the page rebuilt into rows and columns, and `Text::to_markdown` writes the page with each table as a Markdown table, for grids, tables with only rules along the lines, and tables set apart by white space alone, upright, turned, or skewed.

### Changed

- A page is read in about 60 % of the time, with the same text, since the distances to the templates are now computed in 16-bit numbers.
- A page between 200 and 300 dpi takes about as long to read as the same page scanned at 300 dpi, since it is now enlarged to it, and one too large to enlarge within the size limit is still read at its own resolution.

### Fixed

- A page of a few lines that is turned by a quarter or a half is found far more often, since the orientation is now judged on whole characters read as the page is read and no longer on loose pieces of them.
- A texture that breaks into large blobs of about one size is no longer read as lines of rare ideographs, since lines that match poorly and run through each other are now a texture whatever their sizes are.
- A photograph or other texture with no text gives stray characters less often, since a few glyphs that happen to match well in the middle of a texture are now judged with the lines around them and no longer count as text by themselves.
- Small print on a tilted page is read right more often, such as `taken` and `and` that were read with a Hangul letter for the last two letters on a page turned by 15 degrees, since a glyph cut along the tilt now also takes the pixels that lie at least half on ink, which fills the steps that the turn leaves along a stroke.
- A point, a comma, a colon, or a bracket after a Korean syllable is spaced from it far less often, as in `목적.` and `한빛시스템(주)` that were read as `목적 .` and `한빛시스템 (주)`, since a syllable beside a character of another kind is now measured from the edge of its cell and not from its ink.
- Letters, digits, and marks in a Korean line are spaced from each other far less often, as in `38MB`, `SDK`, and `2,739,500원` that were read as `38M B`, `SD K`, and `2, 739, 500원`, since on a line of syllables each of them is now measured between the mean side bearings of its class and not between the ink.
- A word that ends in f, such as of or if, keeps the space after it far more often, as in `of hire` and `if the` that were read as `ofhire` and `ifthe`, since a space is no longer charged for the part of a narrow gap that the two letters beside it account for by how far their ink stands past their advance in the template fonts.
- Japanese く in a blurred scan is read as く and not as the CJK left angle bracket more often, as in お持ちください, since the nearest class of a glyph is now judged against every look-alike on its shortlist, where only the nearest two were judged and a third class a hair ahead of く kept its pair from being asked.
- A blurred scan at 200 dpi is read right far more often, such as small print whose letters ran together into Hangul letters and Han characters, since every page below 300 dpi is now enlarged to it, where a page from 200 dpi up was read at its own resolution.
- A line with many digits, such as a Japanese line of times and prices, loses a kana less often, since a line whose two best fits of glyph size and baseline share one size is now also read under its best fit of another size.
- A texture, such as gravel or paper grain, is read as stray characters less often, since a long line counts as a sign of text around it only by the glyphs of its words above the default confidence floor, and no longer by words too poor to read.
- Small print scanned at 150 dpi or less is read right far more often, such as the opening clause of a page of terms that came out as scattered Hangul letters and Han characters, since a page below 200 dpi is now enlarged under a Lanczos window, which keeps the gaps between blurred letters open where blending neighbours closed them.
- Korean and Japanese set in a serif font are read right more often, such as で in 町内会では, と in 春と秋, and く in ください set in a mincho font, which were read as ゼ, も, and an angle bracket, since a Hangul syllable or a kana now holds a centroid for the serif style beside the one over all fonts, and a line whose glyphs agree on the serif style is read under it.
- A colon, a hyphen, or a bracket in a line with no Han character or kana is never written in its full-width form.
- A colon or a bracket in a Korean line is read in its full-width form less often, since a full-width mark no longer counts as a sign that the line is in an ideographic script.
- Blurred letters are no longer read as one wider glyph, such as ß for the is of Dispatch or a Hangul syllable for the all of pallet in English scanned at low resolution, since a character read with the language model now gets back a share of the typical glyph distance of its line, which evens out what the model charges every character.
- A Korean syllable that is common in letters but rare in the language model corpus, such as 했 in 처리했으며, is no longer read as a look-alike that no text holds, such as 헀, and 랍 in 바랍니다 is read as 랍 and not 람 more often, since only a class the corpus showed fewer than twice now counts as unseen.
- Japanese く in a font that draws it like an angle bracket, as in ください, is read as く and not as the CJK left angle bracket more often, since kana and CJK symbols now carry look-alike pairs as Hangul does, leaving out a kana and its voiced or small form.
- A small full stop, such as the one after 습니다 in a Korean sans-serif font, is no longer dropped or read as a piece of an ideograph, and a comma in small scanned print is read as a comma more often, since every glyph is now also matched against every small mark and its size and place decide.
- A short Korean line that starts with 이, such as 이름, 이영희, or 케이블 in a table cell, is no longer read as 0| with the rest, since a line is now read under its two best estimates of its size and baseline and keeps the reading that costs less.
- A number of narrow digits beside one wide digit, such as 110 in 세종대로 110, is no longer read as 1 1 0, since digits at one pitch are now also joined when the widest of them leaves less than the digit gap of that pitch unfilled.
- A Korean counter after a number, such as 일 in 12일 or 년 in 2026년, is no longer split from the number by a space, since a digit that follows another digit at the pitch of its number is now measured from the edge of its advance to the character after it and not from its ink.
- A number with a narrow digit, such as 12 in 2월 12일, is no longer read with a space after the 1, since a digit pair at the pitch of the other numbers of its line is now joined when most digit pairs of the line sit closer than the digit gap, even when no step breaks that pitch.
- Korean syllables one stroke apart, such as 치 and 지 in 정치적 or 진 and 친 in 의무를 진다, are read right more often, since each Hangul syllable and its two nearest look-alikes now carry a direction learned from the template fonts that tells them apart, which decides between the two when they rank first and second.
- A short Korean line whose syllables all carry a final consonant, such as 주소, 항목, or 홍길동 in a table cell or a form, is no longer split into its upper half and its finals and misread, since two groups stacked over the same columns that together are about one glyph tall are now one line.
- Japanese で in a font that sets its voicing mark above the top of て, as in までです or ので, is no longer read as 七, since the candidate that the shape alone ranks first now always reaches the language model, however the size penalty ranks it.
- A scanned r whose arm touches the next letter, such as re in hire or return, is no longer read as m with that letter, since a valley that holds one thin stroke is now cut at the right end of that stroke and no longer leaves part of the arm on the next letter.
- Two narrow letters a column apart, such as rn in learning or nt in winter, are no longer read as one m, since an ASCII letter or digit is now never read across an empty column.
- A syllable that a lattice cut runs through, such as 공 in 민주공화국 or 무 in 의무 set in a serif font, is no longer dropped from its word, since an edge whose crop set aside a whole end piece as its neighbour's ink read as the shorter glyph and swallowed that piece unread, and such an edge is now not a glyph.
- A line that starts with a circled number or another glyph well taller than its text, such as `② 국가는 법률이 정하는`, no longer loses every space, since its gaps are now measured against the height of its text and not of its tallest glyph.
- A kerned pair whose slants share columns, such as AW in BCAWT or AV in GRAVY, is no longer read as `/V` or a space, since a run is now also cut between its connected letters where they overlap by no more than a kerned pair does.
- The em and baseline of a line are estimated from every glyph of its first reading and not from a sample, so one glyph more or less no longer moves the context of the whole line.

## 0.1.3

### Fixed

- A row of digits typed with spaces and alone on its line, such as `1 2 3 4 5` or `4 7 1 1 9` on a form, is no longer read as one number at 150, 200, and 300 dpi, since a line with no gap but those between three or more digits is now judged against the mean word gap of the lines of its page by the same share that the digit gaps of any other line are, and read again after the page when it came before any line of words, while a lone `11` table cell and `12,500` stay whole.
- A photograph or other texture with no text, and a chart of bars, no longer give junk words such as full-width colons, a lone `l`, and rare ideographs, since a line of few glyphs that match their templates poorly is dropped when the lines around it are alike and their heights vary, and three or more lone solid strokes that share one edge and one width or height, such as the bars of a chart and the pieces of its axis, are not lines, whatever the minimum confidence is, the error of the clean, scan, and photo profiles does not change, and the bytes charged for a component rise from 352 to 384 for the one more count that a group keeps.
- A photographed page whose text lines are only a pixel or two tall, such as a ragged paper edge or grain, no longer panics with `min > max` when the gaps of a line are bounded, since the cap on a gap never falls under the least word gap, and a test reads many small and odd images at dpi values from 1 to 65535 through `read_gray` and the `Reader` push paths and checks that none panics and that the memory bound holds.
- A run of full-width letters or digits on the ideographic grid, such as `ＮＨＫ`, `２０２６`, and `Ａ４`, is no longer read with spaces between its glyphs at 200 and 300 dpi and is read in the full-width forms the page shows, since the run is decided as a whole from the steps between its glyphs and the share of a cell its ink fills, and letters or digits typed with spaces in the half-width forms, such as `A B C` between Korean syllables, keep their ASCII forms, a full-width letter keeps its letter kind in scoring so that `ＡＢＣ` does not end in `０`, and a line whose gaps are all as wide as a space keeps a space at each, while two digits, such as the `11` of a table cell, and the digits around the comma of `12,500` are not spaced across the gap that their narrow ink leaves, since a line with no gap but those between digits has no word gap, a pair of digits at the pitch of its number is not spaced when another pair of the line breaks that pitch, a pair across a gap far under the word gaps of its line is not spaced, and a gap beside a mark that joins two digits is no evidence for the word gap, while digits typed with a space that is under half their height, such as `4 7 1 1 9` in Carlito, keep it, and a number alone in a table cell, such as `101`, keeps its ASCII forms.
- The ragged edge of a photographed page, where the paper meets a brighter desk, and other grain that is only specks, is no longer read as lines of rare ideographs and stray marks, since a group of ragged pieces whose average piece is smaller than two percent of a glyph's area is now texture and never a line, which had also thrown off the glyph size and the reading order of the real lines, and the mean error of the photo profile on the tuning pages falls from 49 percent to 35 percent.
- Small text beside a large logo or emblem, such as a header with a crest and a logotype, is no longer lost or fused into one block with the art at 600 dpi or on a short strip, since lines no longer chain through art taller than a line when they are grown, which had made the typical glyph height several lines tall, where the same page at 300 dpi read only because a rule happened to cut the chain.
- A line of short English words, such as `a small boat lay at the edge of the old mill pond`, keeps its spaces at 150 and 200 dpi, since a full-width letter that stands closer than a full-width advance to its neighbours is now counted as a Latin letter in the first reading of a line, where it had made the line ideographic and left no gap to tell a word gap from a letter gap.

## 0.1.2

### Fixed

- Latin words are no longer split at ordinary letter gaps, such as `a nd`, `val ley`, and `autu m n`, at 150, 200, 300, and 500 dpi, since gaps under the typical gap of a line, taken from the gaps that cannot be word gaps, now count as that gap, so that touching letters no longer make a group of their own and a line with few spaces still splits at them.
- Maps, logos, charts, halftone, and other drawings are no longer read as lines of text such as `■`, `\`, and `l`, while short labels, single characters, list bullets, table digits, and glyphs without a hole, such as 十, 八, 小, and a word of l and i, are still read.
- A box drawn tightly around a word is set apart as line art, so the word inside it is read.
- A page turned by a quarter or a half turn is read exactly like the upright page, since its component boxes are now ordered as an upright page's and its skew is measured against the turned page's own width and height, which had moved the skew by a few thousandths of a degree and changed some glyphs and spaces, and a broken upright strip is no longer turned for an orientation that matches no better than noise, while a page of table cells that reads far better turned is turned even when its sideways reading has more closely matched glyphs.
- A short page of a few lines turned by a half or a quarter turn is detected again, since an orientation is now penalized only for the glyphs it cannot supply next to the orientation that supplies the most on that page, where a fixed budget of 30 glyphs had given every orientation the same missing slots and hidden the difference.

## 0.1.1

### Changed

- A glyph is cropped without the small pieces of its neighbours that reach into its box, such as the hook of an f over the next letter, so Latin letters next to f, r and the like are no longer read as accented letters or as ideographs.
- The script of a character is also judged by the page, and ASCII digits and punctuation take no side, so a table cell of a few glyphs, or a Korean page with full-width parentheses, no longer reads as another script.
- The language model counts the traditional forms of the Chinese corpus too, so traditional Chinese pages no longer read worse with the model than without it.

### Fixed

- A page turned a quarter turn is read as well as the upright page also when its text is short table cells of glyphs that look alike turned over, and a page of small print at a small skew keeps its upright orientation.
- An upright page whose strokes were broken before ocrleaf got it, such as a light scan cut at a fixed threshold and passed to `Reader::push_bits`, is no longer read turned by half or a quarter, because a page leaves upright only for an orientation with more closely matched glyphs as well as a better average.

## 0.1.0

### Added

- `Reader` reads a page from its rows, handed over one at a time as 8-bit gray or as packed 1-bit where 0 is black, as PDF stores it, and `read_gray` reads a page held in one slice.
- `Text` gives the lines in reading order with their words, boxes in input pixels and confidences, the straight rules of the page, and the rotation and skew of the page.
- `Options` and `Limits` bound the memory (20 MiB by default), the components, the work, and the pixels, and `Error` says why a page failed through its `ErrorKind`. A page with more components than the limit or the memory affords is read from its largest components.
- Pages are scaled to 300 dpi, binarized adaptively, deskewed, and split into lines and blocks in reading order. Characters are matched against templates computed from open fonts for Hangul, hanzi, kana, Latin, and common symbols, with no trained model, and a page is decoded with a character bigram model, word spacing by script, and orientation by recognition.
- The `read_pgm` example reads a binary PGM file.
