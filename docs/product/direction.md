# Product direction

Defines what ocrleaf is.

## Background

Document readers meet pages that hold only a picture of their text, such as scans and image-only PDFs. Existing OCR engines either need a trained neural network with hundreds of megabytes of memory, or bind to a C++ library, which a light pure Rust reader cannot carry.

## Decisions

- ocrleaf is a library crate that reads the text of a page image, with its lines in reading order.
- The target is printed, structured documents: office documents exported to PDF and their scans, including skew, low resolution, columns, and tables.
- Handwriting and photographs of pages are not goals, and support for them is welcome only when it costs the target nothing.
- Korean, Chinese in simplified and traditional forms, Japanese, and English come first, and the design leaves room for other scripts.
- Recognition uses no trained model: characters are matched against templates computed from openly licensed fonts, and a character bigram table from openly licensed text breaks ties.
- Reading a page never takes more than 20 MB of peak memory, which tests enforce.
- Work grows linearly with the size of the image, which tests check by counting work, not by timing.
- The public API holds only what reading a page needs: the input image, the options with the limits, the text output, and the error with its kind.
- The input arrives row by row, as 8-bit gray or packed 1-bit, so that no caller needs to hold a whole gray page, and the output has lines with words, boxes, and confidences, the rules, and the rotation and skew of the page.
- Well-known, widely used crates may be used where they fit, under licenses compatible with MIT OR Apache-2.0.
- All code is written fresh for ocrleaf, and other OCR engines and papers serve only to understand the methods.
- No GPL or AGPL code is read at all, and such projects inform the design only through their documentation and behavior.
- A damaged or hostile image fails with an error or yields what can be read, and never panics, hangs, or exceeds the memory bound.

## Open

None
