# Public API

Decides what the `ocrleaf` crate exposes and how its limits bound a page.

## Background

Two sibling crates call it: one feeds pages decoded row by row from PDF image streams, and one feeds pictures embedded in documents. Both must keep a hard memory bound and never panic on hostile input, and the maintainers keep a public API as small as the job allows.

## Decisions

- The API is one streaming type, `Reader`, and `read_gray` for a page that is already one slice, and everything else is input and output data, `Options` with `Limits`, and `Error` with `ErrorKind`.
- `Reader::new` takes the width, the height, the resolution, and the options, and fails before it allocates anything the page decides when a size or resolution is zero or a limit is passed.
- Rows arrive from the top, and the rows of one page are all of one kind.
- `push_row` takes 8-bit gray with 0 black.
- `push_bits` takes packed 1-bit with the first pixel in the high bit, 0 black and 1 white, as PDF has it for a 1-bit DeviceGray image with Decode [0 1] or an image mask, CCITTFaxDecode with BlackIs1 false, and JBIG2Decode, so the caller passes decoded rows as they are.
- Packed rows at a resolution the stages accept skip binarization and fill the page as they are, and at other resolutions they are resampled as black and white gray and then binarized.
- An unknown resolution is `None` and reads as 300 dpi, and it is not estimated from the text, since that needs the whole image, which a streaming input does not hold.
- The first error ends the page, every later call returns that error, and `finish` consumes the reader.
- The output is `Text`, which holds the lines in reading order, the rules, the tables, the rotation, and the skew.
- Every output type is `non_exhaustive` with public fields, so the API grows without breaking callers.
- A line has its text, its box, and its words, and a word has its text, its box, and its confidence.
- Boxes are axis aligned, in pixels of the input image, with exclusive far edges, as `f32`.
- The rotation is the clockwise turn in degrees that makes the page upright, which is 0, 90, 180, or 270.
- The skew is the tilt of the lines in degrees after that turn, positive when they run down to the right.
- The confidence is from 0 to 1, comes from the mean template distance of the characters of a word against the rejection threshold with the size and position penalty and the prior taken under fixed weights rather than those of the template file, so that a new choice of those weights leaves it alone, and ranks words without being a probability.
- A word below `Options::min_confidence` is dropped, and a line left with no word is omitted.
- The default confidence threshold is the highest round value that does not raise the error rate of the tuning pages.
- A rule is two endpoints in input pixels, traced on the pixels of the page itself, so rules are found on a turned page too and come in no particular order.
- `Text::to_plain_string` joins the lines with newlines.
- A table has its box, the indices of the lines it was read from, and its cells as rows of equal length, so a caller has the lines and the grid of the same text.
- `Text::to_markdown` joins the lines with newlines as well, but writes each table where its first line was as a Markdown table whose first row is the header, set apart by a blank row on each side, with `\` and `|` in a cell escaped, and the lines outside tables pass through as read.
- `Limits` has the most pixels of the input, the most bytes of memory, the most components, and the most work, and a page that passes the pixels, the memory, or the work fails with `LimitExceeded`.
- The default memory limit is 20 MiB.
- The memory limit is kept by a crate-internal governor that charges every buffer the page decides from its size before it is allocated and releases it when its stage ends.
- A test asserts that the heap never passes the memory limit, whether the page is read or refused.
- The components get the memory that is left after the page, up to the component limit, at a fixed cost each, so a small memory limit lowers how many components a page may hold.
- A page with more components than that is read from its largest components, so that a dithered photo or a noisy region costs no text line outside it.
- A page fails with `LimitExceeded` for its components only when the memory left cannot hold even one.
- A line that needs more memory than is left fails the page, after its edges drop their joins when that is enough.
- Work is the stage counter of the crate, checked after every row, stage, and line, so a limit is a fixed amount of work that is the same on every machine.
- `ErrorKind` is `InvalidInput` for a wrong row, size, or order of calls, `LimitExceeded` for a limit or a page larger than ocrleaf reads, and `CorruptData` if a built-in table fails to parse, which never happens in a published build.
- The recognizer and the language model are built in `finish`, so a reader holds only the rows it needs while rows arrive.

## Open

- A cooperative cancellation hook, which no caller has asked for.
- Turning off the search for the page orientation, for callers that know it.
- Estimating the resolution of a picture from the height of its text.
- Packed rows for a PDF image with Decode [1 0], which the caller inverts before it passes them, since the reader takes the default polarity only.
