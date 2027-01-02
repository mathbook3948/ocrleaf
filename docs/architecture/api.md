# Public API

Decides what the `ocrleaf` crate exposes and how its limits bound a page.

## Background

Document readers call it with pages decoded row by row from PDF image streams and with pictures embedded in documents. They need a hard memory bound and no panic on hostile input, and the public API stays as small as the job allows.

## Decisions

- The API is one streaming type, `Reader`, and `read_gray` for a page that is already one slice, and everything else is input and output data, `Options` with `Limits`, and `Error` with `ErrorKind`.
- Every output type is `non_exhaustive` with public fields, so the API grows without breaking callers.
- `push_bits` takes packed 1-bit rows in the polarity that PDF 1-bit images, CCITT, and JBIG2 decode to, so a caller passes decoded rows as they are.
- A page of unknown resolution reads as 300 dpi unless the height of its text shows a small picture such as a screenshot, and is then enlarged to the height of body text, since a declared resolution is seldom known for a picture and small text read as it is loses whole columns.
- Body text counts as 40 pixels tall, about the height of a line of 10 point print at 300 dpi, and text from 24 pixels up, which is about 6 point print there, is left as it is, since print that small exists and a picture of it read as a screenshot would be enlarged for nothing.
- A resolution the caller gives is never overruled by the height of the text.
- `read_gray` enlarges such a page from its gray pixels and `Reader` from the packed page, since a stream is gone by then and the packed page still reads far better enlarged than not.
- The first error ends the page, and every later call returns that error.
- The recognizer and the language model are built only in `finish`, so a reader holds only the rows it needs while rows arrive.
- Boxes are in pixels of the input image, and rules are traced on the pixels of the page itself, so they are found on a turned page too.
- Tables come with the indices of the lines they were read from, so a caller has the lines and the grid of the same text.
- Confidence is judged under fixed weights rather than those of the template file, so a new choice of those weights leaves it alone, and it ranks words without being a probability.
- The memory limit is kept by a crate-internal governor that charges every buffer the page decides from its size before it is allocated, and a test asserts that the heap never passes the limit, whether the page is read or refused.
- Components get the memory left after the page, and a page with more is read from its largest components, so a dithered photo or a noisy region costs no text line outside it.
- Work is a crate-internal stage counter rather than time, so a work limit is the same on every machine.
- A read uses every thread the machine offers unless `Options::threads` sets fewer, since most callers read one page at a time, and a caller that reads pages side by side sets one.
- The threads share only the matching of the glyphs of one line, and its results are placed by glyph, so the text, the work counted, and every choice the memory decides are the same for any number of threads.
- The work areas of the helping threads are charged for the span of that matching alone, and a read that cannot afford them goes on with fewer threads rather than fail.

## Open

- A cooperative cancellation hook, which no caller has asked for.
- Turning off the search for the page orientation, for callers that know it.
- Shrinking a page of unknown resolution whose text is much larger than print.
- Packed rows for a PDF image with Decode [1 0], which the caller inverts before it passes them.
