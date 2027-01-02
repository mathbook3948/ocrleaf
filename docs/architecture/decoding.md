# Page decoding

Decides how the glyphs of a text line become text, with the line cut into pieces, a language model, and the spaces between words.

## Background

Characters touch, break into pieces, and stand beside noise, so one glyph image per character cannot be assumed. A line is therefore read as the best path through a lattice of possible cuts, scored by the recognizer, the geometry of the line, and a character bigram table.

## Decisions

- A line is cut in its deskewed frame by looking up the page through the frame, never by turning pixels.
- A line is over-segmented at the valleys of its vertical projection, between kerned letters that share columns, and by forced cuts in runs too wide to be one glyph, and the lattice chooses which cuts to keep by recognition.
- A valley that holds one thin stroke is cut at the right end of that stroke, since such a stroke is far more often the reach of the left letter, such as the arm of r or the bar of f and t, while a valley with strokes above and below, such as the inside of o, is cut at its middle so round letters split the same way whichever way up the page is read.
- An underscore is cut from a neighbour that shares a few of its columns, as kerned letters are, since a cut at the end of the stroke took the letter before it along.
- An underscore counts as a space to the language model on both of its sides, since it parts the words of a name such as `ROAD_CODE` and the corpus shows none.
- A digit wider for its height than the page has drawn that digit pays by the square of what it stands beyond the widest one shown, in the same scale of class deviations as the rejection threshold, since a font sets its digits on one narrow advance and the `O` and `D` of a narrow capital face otherwise read as `0` in a name, where the language model knows no word.
- The page learns the width of a digit only from a number of two or more values that touches no letter and no underscore, so a name misread as digits teaches it nothing, and a digit within the widths shown pays nothing, since a blurred page scatters them, and a cost counted from the mean width read the `15:00` of an English page at 96 dpi as `IS:00`.
- A line that reads a digit beside a letter before the page has shown that digit is read again after the last line.
- A class after an asterisk is judged as the first of a word, and the asterisk does not pay as an unseen class, since the corpus was cleaned of it as markup.
- A piece that only a forced or kerned cut made is flagged, so a line read without joins, never reads half a character.
- An edge of several primitives whose crop sets aside a whole end primitive as a neighbour's ink is not a glyph, so it cannot read as the shorter glyph and swallow that primitive unread.
- Noise costs the rejection threshold for every primitive it spans, so a run of unreadable primitives never beats the characters inside it.
- An ASCII letter or digit is never taken from an edge that holds an empty column, since it is one piece across its width in every font, so r and n a column apart do not read as m.
- A candidate pays for every primitive beyond the first that its edge holds, except a Hangul syllable, since the summed distances of several correct letters would otherwise lose to one wrong glyph over all of them.
- A Hangul syllable is never read from an edge wider than the syllable cell of its line when the piece at either end of the edge is less than half as tall as the text of the line, since such an edge held a syllable and the middle dot U+00B7 beside it and read as the syllable alone.
- The syllable cell is the height of the text widened by the middle one of the proportions the syllables of the first reading show against the shapes of their classes, and never narrowed, so a line stretched sideways to 110 or 130 percent keeps every syllable.
- The cell alone is not the limit, since the widest syllables of a line, such as `사` and `쪽`, reach past it, and neither is the pitch of the syllables, since a justified line and a table cell set syllables wider apart than the pitch the line shows.
- A full-width mark read in a line with no Han character, kana, or CJK symbol is written as its ASCII mark unless the page so far is mostly ideographic, since only those characters set the cells a full-width mark stands in and a Korean line never holds one.
- A full-width form of an ASCII mark pays as an ideographic character but is not counted toward the script of a line or a page, since it has the shape of its ASCII mark and a first reading that took a few colons of a Korean line for full-width ones would otherwise make the next ones cheaper.
- A candidate pays for its script against the line and the page read so far, so a table cell of a few glyphs follows the script of its page and a Latin line does not read a pair of letters as a Han character.
- A Han character that not every writing system writes pays by how many times fewer such characters the page has shown of its systems than of the system shown most, since a simplified, a traditional, and a Japanese form of one character differ by a stroke or two and the page itself says which of them it writes.
- The writing systems of a class are the character sets GB 2312, Big5, and JIS X 0208 that hold it, and the template file carries them for every class, since those sets are what the classes of Han characters were taken from.
- A kana is a character of Japanese alone whatever set holds it, so a page of kana counts as Japanese before it shows a Han character, and a stroke on a Chinese page pays to be read as a kana, such as `ー` for `一`.
- The katakana middle dot U+30FB belongs to no writing system, since Chinese text sets it between the parts of a name.
- The Latin middle dot U+00B7 is a mark of Chinese text and of no Japanese text, since JIS X 0208 holds only the katakana middle dot, so on a page that has shown kana the dot of a line is read as the katakana one whatever a corpus of another language says of the Latin one.
- A mark pays for its writing systems and is no evidence of them, so the middle dots of a Korean page do not speak for Chinese.
- Only the lines read before a line count toward its writing system, so a line is read once and its own misreadings do not vote.
- A word counts toward the writing system of its page as much as its reading is sure, and the count of the system shown most stops at the mass the script of a page has, so a misreading in noise weighs little and a long page still reads a few characters quoted from another system.
- A jamo gets the prior of a rare class back unless it touches a letter, a digit, a syllable, or an ideographic character, since Korean print sets a jamo by itself as the label of a choice, such as `ㄱ.` and `ㄴ,`, and a jamo inside a word is a piece of a syllable or a blurred letter.
- A jamo is turned away as noise by its distance without the prior, since the prior says how rare a class is and not how far the ink is from it.
- A mathematical operator of U+2200 to U+22FF gets the prior back as a jamo does, since two letters that touch have the shape of one, such as `∞` for `ee`.
- The katakana middle dot U+30FB is no rare class on a line where a character that stands in a cell costs less by its script than a syllable and than a letter, since Japanese text sets the dot between words, after a letter, and at the head of a list item, and the Hangul middle dot U+318D, which stands apart at no cost, was read in its place with a space on each side.
- The ranking drops the prior of the dot on such a line, and the decoder charges nothing, since a dot ranked without the prior on every line took a place among the few candidates of each small mark, and a hyphen of an English scan read as a middle dot.
- The katakana middle dot is no evidence of the script of a page, since it is a mark and a middle dot of a Korean page read as one would otherwise speak for Japanese.
- An arrow is not a rare class, since print sets one between two letters with no space, such as `A→B`, and with the prior it read as a dash there.
- A character read with the language model gets back a share of the typical glyph distance of its line, since the model charges every character and a reading of fewer characters, such as one wide glyph over two blurred letters, would otherwise win.
- A character gets back no more than the distance of the nearest candidate of its edge, and a piece left as noise gets the same share, since a line of nothing but noise has a large typical distance and its strokes that sit on a bar or a dot would otherwise be paid to become characters.
- A reading with the language model has a join cost of its own, since the share given back already favours one character for each piece, and the cost of a reading by shape alone on top of it split a wide letter such as W in two.
- The two contexts of a line are compared before that share is given back, since each context flatters the reading that fits it and the share would add a lean toward the one that cut the line into more characters.
- A class that the corpus never showed pays a cost of its own, and only a class too rare to keep a pair in the table counts as never shown, so a syllable rare in the corpus, such as 했, is never taken for one no text holds, such as 헀, while a class seen once, which may be a slip of the corpus, still pays it.
- Only a corpus of the language that writes a class shows it, so an accented Latin letter, a syllable, or a kana quoted a few times in text of another language stays never shown, where a few quoted names would make a letter such as ñ a candidate on every English page.
- A first path by shape alone gives the line context and the gaps, and the two best contexts are both tried on every line, with the best context of another em where those two share theirs, and the cheapest beam reading kept, since a first path that took a syllable as pieces fits a baseline that makes every true syllable of a short line look misplaced, and one full of small digits fits an em that makes every kana look too large.
- The final reading is a beam search whose states are the last character, so the language model sees the pair it scores.
- Every page starts with a fresh edge budget, so what a page reads never depends on the pages read before it.
- The memory and work of a line are bounded by its window and the page budget, not by the width of the page, and a line the budget cannot cover is read by shape alone, so every line with ink yields text and no page is cut short.
- The language model is a hashed table of bigram costs over the classes and a space token, with absolute discounting and a backoff to the unigram, so a pair the corpus never showed is not ruled out.
- A cell of that table holds twelve bits of the hash of its pair beside the cost, since with four bits more than one pair in a hundred that the corpus never showed met a cell of another pair with its mark and took that pair's cost, such as a digit before the hyphen U+2010 at the cost of a common pair.
- A pair whose cost is beyond the largest a cell can say stays out of the table when the backoff is nearer its cost than that largest value, since a pair seen twice in a large corpus otherwise cost as little as a pair a thousand times more common, such as i0 beside iO.
- The table keeps its number of cells and so doubles in bytes, since the same bytes with half the cells left more pairs without a cell and read the held-out pages worse.
- The first character of a line goes on from the last character of the line that ended just above it, when that character is a syllable or an ideographic character, or starts after a space and then also pays for the space after that last character, whichever costs less, so a word broken between two lines is read as one word without the line being bound to go on.
- A line that starts afresh pays for the end of the word above, since the line above paid for it whatever came next and a first character common after a space otherwise won over one that only goes on a word, such as 있 over 었 beneath a line that ended in 사귀.
- The corpus is public statutes and court texts in Korean, Chinese, and Japanese and public domain books in English, each language weighted to the same mass so no language drowns the others.
- Korean also counts the answers of public offices to civil complaints, since statutes hold no polite ending and the model then took the syllables of a request such as 주세요 for others that statutes use.
- The corpora of one language share its mass equally whatever their sizes, so the larger text of one register does not drown the other.
- Traditional Chinese has no corpus of its own, so Chinese lines are also counted with their characters converted to traditional forms.
- The corpus is read from pinned files, only counts are kept, the raw text is never committed, and no line of any evaluation page is in it.
- A run of three or more of one mark other than the period is left out of the counted text, since it is a rule drawn with the mark and a hyphen then read as two.
- The weights of the decoder and the recognizer are chosen together by one deterministic coordinate search, `mise run tune`, on the tuning pages read with and without the language model, since a weight that only the language model makes up for leaves worse a caller who turns the model off.
- The decoding weights live in the bigram file, and rebuilding the language model keeps them.
- Word gaps are found per line by a two-class threshold on the logarithm of the gaps, and a space is put where the threshold and the language model agree.
- A space between two letters or marks of an alphabet is not charged for the part of a gap short of the word gap that the reach of the two accounts for, since the ink of a letter such as f stands past its advance in many fonts and the gap after a word that ends in it is narrower than the other word gaps of its line.
- The reach of a class is what its side bearing in the template fonts falls short of that of a typical lowercase letter, with one deviation across the fonts added, since the font of a page is not known, and the template file carries it for every class.
- The part of that reach past the mean letter gap of the line counts half, since the gap between two letters of one word cannot shrink below nothing while a word gap still can, so two letters that both reach, such as the f and j of fjord, are not parted.
- A reach or a side bearing, which the fonts give by the em, is turned into pixels by the text height of the line, since the em of a page is not known apart from its text.
- The reach gives room only on a line measured between the ink, since on a line with a pitch the bearings already put the reach of a letter back into its gap.
- A joined reading is charged as if its gap were wider by what the mean side bearings of the two classes fall short of that of a typical lowercase letter, with no deviation added, since a gap that such a hook narrows to the word gap of the line would otherwise cost neither reading anything and the language model would join the two words, while the deviation, which every pair of letters carries, would part the letters of a word.
- That room is given to a space and never to a joined reading, since a spaced reading already pays the model one step more than a joined one and the same room on the other side joined words across a narrow word gap.
- Gaps are measured against the height of the line without its oversize glyphs, so a circled number or a tall bracket does not make every gap of its line look narrow.
- That height is measured along the lean of the line, the straight line through the middles of its glyphs that stand at least half as tall as the usual glyph of the line, so a comma or a dash sets no lean, since a line left half a degree off level stood a quarter taller between its highest and lowest glyph, every bound on a gap grew with it, and a line whose word gaps then fell under the bound lost all its spaces.
- A small mark such as a comma or a point gives no evidence for the word gap, since the room around its ink says nothing about spaces.
- Digits stand on a fixed advance, so digit gaps are judged by the digit pitch of the line, and a digit at that pitch is measured from the edge of its advance to a character of another kind, so 12일 is not split.
- A line that holds two digits side by side and whose gaps do not fall into two groups takes the word gap of its page when one of its gaps touches no digit, since the gaps beside its digits blur the two groups of a line of numbers between a few words, while a line without such a pair takes none, since a heading set with wide letter spacing shows one group of gaps and no word gap and a first reading may take one of its pieces for a digit, a line whose every gap touches a digit takes none, since a narrow digit leaves a gap as wide as a word gap inside a number, and a line mostly of characters set in cells takes none, since such a line is written without spaces.
- A line of digits alone read before the page has shown a word gap is read again after the last line, so a row such as 1 2 3 4 5 is spaced whatever its place on the page.
- A single pair of digits sets the digit pitch of its line when the wider digit nearly fills the step, as two pairs do.
- A line that shows no digit pitch of its own takes the mean digit pitch of the lines read before it, scaled to its height, when its digits step by about that pitch, so the one two-digit number of a line is not spaced inside where a narrow 1 leaves a gap as wide as the word gaps between syllables.
- A line with too few syllables to show their pitch is measured by the mean pitch of the syllables of the lines read before it, scaled to its height, so the short last line of a paragraph and a heading with a digit are spaced by the rule of the lines around them and not by their ink gaps.
- Hangul syllables stand on a fixed pitch, so their gaps are measured from center to center minus that pitch, and every other gap between the ink.
- A syllable beside a character of another kind is measured from the edge of its cell on the pitch and not from its ink, since a syllable with narrow ink, such as 적, leaves room in its cell that reads as a space before a point or a bracket.
- On a line with a pitch, a character that is no syllable gives up the mean side bearing of its class in the template fonts, since a line of syllables sets its word gap by cells while the ink of a capital or a digit stands a bearing inside its advance on each side, and a digit beside a digit gives it up only on a line that shows no digit pitch, where nothing else says that a narrow 1 and the digit after it are one number, such as the 15 of the first date of a page.
- A digit beside a digit on such a line gives up, on the facing side, half the width it lacks to the widest digit of its line when that is more than the mean bearing, since the digits of a font stand in cells of about one width with a narrow 1 at the middle of its cell, so the mean bearing of the fonts left 15 of a font with wide digit cells read as 1 5.
- The widest digit of a line of three digits or more is its second widest, so one wide glyph that the first reading took for a digit sets no room.
- Gaps between two ideographic characters give no evidence for the word gap, and they are spaced only across a full-width space, where the language model decides.
- On a line whose first reading shows an ideographic character, the gap between two full-width characters is measured between their cells, the ink gap less the mean side bearings of the two classes, so the room that a comma, a full stop, or a bracket leaves in its cell is not taken for a full-width space.
- The side bearings of a class are stored whole and not held to a byte, since a full-width mark leaves more than half of its cell empty.
- On a line with a pitch a character gives up its bearing only within the bounds the one-byte storage of earlier template files held, which is a kept limit and not a measure of the line, since a piece of a syllable that the first reading took for a narrow full-width character would otherwise give up most of a cell it does not stand in.
- A bound from the cell of the line, half of the pitch less the ink, does not replace that limit, since a narrow piece of a syllable leaves nearly half a cell under it.
- Whether a run of letters or digits stands on the full-width grid is decided once for the whole run, only on a line with an ideograph or syllable, and the run is then written whole in the full-width or the ASCII forms, since a page shows one form and the twins share one shape.
- The language model can be turned off, which leaves the recognizer, the geometry, and the word gap.
- The orientation of a page is one of four quarter turns, chosen by reading the start of its longest lines in each as the page itself is read, without the language model, and the upright page is kept unless another clearly wins, since noise must never turn an upright page.
- A character as thin as a bar says nothing about the orientation, since a text line seen from its side is a bar too.
- A page whose upright lines the memory limit cannot hold while its orientation is judged stays upright.
- A quarter turn is a turn of how the page is looked up and of the component boxes, never of the pixels, so a turned page reads exactly like the upright one.
- The bigram file is parsed through one validating gate that refuses a file with a wrong size, a value out of range, or a character list other than that of the templates in use.

## Open

- A justified Japanese line whose pitch is stretched well past its height has its full-width runs read in the ASCII forms with spaces.
- A run of spaced half-width letters whose advance with the space equals the cell pitch of its line is read in the full-width forms.
- A line of full-width letters or digits with no ideograph or syllable on it has no grid to stand on and is read in the ASCII forms.
- The digit spacing constants come from rendered probes and not yet from the tuning pages.
- A pair of narrow letters such as i and l is judged against the line height, so an isolated `ill` can be spaced.
- A page that is truly turned but whose strokes are too broken to match any glyph closely is read upright.
- A page turned a quarter turn loses the cell separation of its table rules when its lines are grown, since rules are traced for line growth only on the upright page.
- Fullwidth digits and punctuation cannot be told from their ASCII forms by shape, and the language model only helps when the neighbours settle it.
- The tuning pages are set in the evaluation fonts, so only new text and new layouts keep the held-out pages apart from them.
- The held-out pages hold a page of each language, so a change of the model for one language is not judged only by the pages of the others.
- A held-out page judges only changes made after it joined, and a page that is to judge one change takes its text from an outside source and a font that no template was fitted on, chosen before that change is measured on it.
- The committed weights still come from earlier searches on single glyphs and the held-out template fonts, and a search by `mise run tune` replaces them once it reads no profile worse.
- The traditional conversion takes the first variant of a character, so a character with several traditional forms counts for one of them only.
