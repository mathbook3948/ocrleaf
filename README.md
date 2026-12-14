# ocrleaf

[![CI](https://github.com/mathbook3948/ocrleaf/actions/workflows/check.yml/badge.svg)](https://github.com/mathbook3948/ocrleaf/actions/workflows/check.yml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)

English | [한국어](https://github.com/mathbook3948/ocrleaf/blob/main/README.ko.md)

An OCR engine in pure Rust for printed documents, with no trained model.

ocrleaf reads the text of page images such as office documents exported to PDF and their scans. It is built for Korean, Chinese, Japanese, and English first. It is designed to recognize characters by comparing them with templates computed from open fonts, so there is no neural network to download or run, and to read a whole page within 20 MB of memory.

ocrleaf is under development and has no release yet.

## Contributing and security

Contributions are welcome. [CONTRIBUTING.md](https://github.com/mathbook3948/ocrleaf/blob/main/.github/CONTRIBUTING.md) covers setup, checks, and commit style. Design decisions are in [docs](https://github.com/mathbook3948/ocrleaf/blob/main/docs/README.md), and changes are in the [changelog](https://github.com/mathbook3948/ocrleaf/blob/main/CHANGELOG.md).

If you find an image that makes ocrleaf panic, hang, or run past its memory bound, report it privately through [vulnerability reporting](https://github.com/mathbook3948/ocrleaf/security/advisories/new) as [SECURITY.md](https://github.com/mathbook3948/ocrleaf/blob/main/.github/SECURITY.md) describes, not in a public issue.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/mathbook3948/ocrleaf/blob/main/LICENSE-APACHE))
- MIT license ([LICENSE-MIT](https://github.com/mathbook3948/ocrleaf/blob/main/LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
