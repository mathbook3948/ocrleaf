# ocrleaf

[![CI](https://github.com/mathbook3948/ocrleaf/actions/workflows/check.yml/badge.svg)](https://github.com/mathbook3948/ocrleaf/actions/workflows/check.yml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)

English | [한국어](https://github.com/mathbook3948/ocrleaf/blob/main/README.ko.md)

An OCR engine in pure Rust for printed documents, with no trained model.

ocrleaf reads the text of page images such as office documents exported to PDF and their scans. It is built for Korean, Chinese, Japanese, and English first. It is designed to recognize characters by comparing them with templates computed from open fonts, so there is no neural network to download or run, and to read a whole page within 20 MB of memory.

ocrleaf is young, and its accuracy and API will still change before 1.0.

## Install

```bash
cargo add ocrleaf
```

## Usage

Hand over the rows of a page one at a time, from the top, and read the text when the last row is in. A row is 8-bit gray where 0 is black and 255 is white, or packed 1-bit where 0 is black and 1 is white, as PDF stores it. ocrleaf never holds the gray page.

```rust
let options = ocrleaf::Options::default();
let mut reader = ocrleaf::Reader::new(width, height, Some(300), &options)?;
for row in rows {
    reader.push_row(row)?;
}
let text = reader.finish()?;
for line in &text.lines {
    println!("{}", line.text);
}
```

`Text` holds:

- the lines in reading order, each with its words, their boxes in pixels of your image, and a confidence from 0 to 1 for each word
- the straight rules of the page, such as table borders and underlines, as segments in the same pixels
- the rotation that makes the page upright and the skew of its lines

`Reader::new` takes the resolution of the image in dots per inch, or `None` to read it as 300 dpi. `read_gray` reads a page that is already in one slice. `Limits` caps the memory, which is 20 MiB by default, and also the components, the work, and the pixels, and a page that passes one fails with an error instead of running on, except that a page with more components than the limit or the memory affords is read from its largest components.

To try it on a file, run the example on a binary PGM image:

```bash
cargo run --release --example read_pgm -- page.pgm 300
```

## Contributing and security

Contributions are welcome. [CONTRIBUTING.md](https://github.com/mathbook3948/ocrleaf/blob/main/.github/CONTRIBUTING.md) covers setup, checks, and commit style. Design decisions are in [docs](https://github.com/mathbook3948/ocrleaf/blob/main/docs/README.md), and changes are in the [changelog](https://github.com/mathbook3948/ocrleaf/blob/main/CHANGELOG.md).

If you find an image that makes ocrleaf panic, hang, or run past its memory bound, report it privately through [vulnerability reporting](https://github.com/mathbook3948/ocrleaf/security/advisories/new) as [SECURITY.md](https://github.com/mathbook3948/ocrleaf/blob/main/.github/SECURITY.md) describes, not in a public issue.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/mathbook3948/ocrleaf/blob/main/LICENSE-APACHE))
- MIT license ([LICENSE-MIT](https://github.com/mathbook3948/ocrleaf/blob/main/LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
