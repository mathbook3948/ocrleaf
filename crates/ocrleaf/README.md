# ocrleaf

[![CI](https://github.com/mathbook3948/ocrleaf/actions/workflows/check.yml/badge.svg)](https://github.com/mathbook3948/ocrleaf/actions/workflows/check.yml)
[![Crates.io](https://img.shields.io/crates/v/ocrleaf.svg)](https://crates.io/crates/ocrleaf)
[![Documentation](https://docs.rs/ocrleaf/badge.svg)](https://docs.rs/ocrleaf)
[![License](https://img.shields.io/crates/l/ocrleaf)](#license)

English | [한국어](https://github.com/mathbook3948/ocrleaf/blob/main/README.ko.md)

An OCR engine in pure Rust for printed documents, with no trained model.

ocrleaf reads the text of page images, such as office documents exported to PDF and their scans, and gives back the lines in reading order with a box and a confidence for every word. It is built for Korean, Chinese, Japanese, and English first. Characters are recognized by comparing them with templates made from open fonts, so there is no neural network to download or run. The crate has no dependencies, and it reads a page within 20 MiB of memory.

ocrleaf is young, and its accuracy and API will still change before 1.0.

## Examples

Each picture below and the text ocrleaf reads from it, unedited, mistakes included.

### A table

A table from a published paper, rendered at 300 dpi.

<img src="https://raw.githubusercontent.com/mathbook3948/ocrleaf/main/.github/assets/table.png" alt="A table with two columns, CSV file name and Description, between horizontal rules" width="600">

```text
BCAWT returns CSV files containing the CUB indices output (Table 1).
Table 1: Explanation of the CSV output files from BCAWT. (Abbreviations)

| CSV file name | Description |
| --- | --- |
| ATCG | contains ; gene id, GC, GCI, GC2, GC3, GC12, AT, AT3 A3, T3, C3, G3, GRAVY, AROMO and, Gene Length |
| CA RSCU | contains ; each RSCU result for each codon in each genes |
| CA RSCUcodons | contains ; correspondence analysis first 4 axis for each codon |
| CA_RSCUgenes | contains ; correspondence analysis first 4 axis for each gene |
| CAl | contains ; gene id and CAl index |
| ENc | contains ; gene id and ENc index. |
| P2-index | contains ; gene id and P2 index |
| optimal codons | contains; putative optimal codons detected |
```

ocrleaf finds the table between its rules, rebuilds its rows and columns, and writes it as a Markdown table with `Text::to_markdown`. The same cells are in `Text::tables`, and the lines they were read from stay in `Text::lines`. Here a few letters are misread, such as CAI as `CAl`, and most underscores in names like `CA_RSCU` are lost.

### A skewed scan

Two paragraphs of a published paper rendered at 200 dpi, then turned 2.5 degrees, blurred, and given noise, the way a page fed crooked through a scanner looks.

<img src="https://raw.githubusercontent.com/mathbook3948/ocrleaf/main/.github/assets/scan.png" alt="Two paragraphs of English text, tilted slightly and grainy like a scan" width="720">

```text
At a high level, the tidyverse is a language for solving data science challenges with R code lts
primary goal is to facilitate a conversation between a human and a computer about da■ Less
abstractly, the tidyverse is a collection of R packages that share a high-level design philosophy
and low-level grammar and data structures, so that learning one package makes it easier to
learn the next
The tidyverse encompasses the repeated tasks at the heart of every data science project:
data import, tidying, manipulation visualisation, and programming. We expect that almost
every project will use multiple domain-specific packages outside of the tidyverse: our goal
is to provide toolin for the most common challenæs: not to solve evew oossible nroblem
```

ocrleaf measures the tilt as 2.5 degrees and reads each line straight across, but the blur and noise cost letters and periods: `lts` for Its, `toolin` and `challenæs` for tooling and challenges, `evew oossible nroblem` for every possible problem, a colon for a semicolon, and a `■` for the end of data.

The table is from "BCAWT: Automated tool for codon usage bias analysis for molecular evolution" by Anwar, Journal of Open Source Software, 2019 ([doi:10.21105/joss.01500](https://doi.org/10.21105/joss.01500)), and the paragraphs are from "Welcome to the Tidyverse" by Wickham et al., Journal of Open Source Software, 2019 ([doi:10.21105/joss.01686](https://doi.org/10.21105/joss.01686)), both under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The files and the script that remakes these examples are in [.github/assets](https://github.com/mathbook3948/ocrleaf/tree/main/.github/assets).

## Install

```bash
cargo add ocrleaf
```

ocrleaf needs Rust 1.100 or newer. To try the command line example from a clone, turn an image into binary PGM first, for example with ImageMagick:

```bash
git clone https://github.com/mathbook3948/ocrleaf
cd ocrleaf
magick page.png page.pgm
cargo run --release --example read_pgm -- page.pgm 300
```

The last argument is the resolution of the image in dots per inch.

## Usage

Give `read_gray` a page of 8-bit gray pixels, where 0 is black and 255 is white, as your image decoder gives them:

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (width, height, pixels) = decode_your_image("page.png")?;
    let options = ocrleaf::Options::default();
    let text = ocrleaf::read_gray(width, height, Some(300), &pixels, &options)?;
    println!("{}", text.to_plain_string());
    for line in &text.lines {
        for word in &line.words {
            println!("{} at {:?}, confidence {:.2}", word.text, word.bounds, word.confidence);
        }
    }
    Ok(())
}
```

The resolution may be `None`, which reads the page as 300 dpi. Boxes are in pixels of your image. Besides the lines, `Text` holds the straight rules of the page, such as table borders and underlines, its tables rebuilt into rows and columns, the turn that makes the page upright, and the skew of its lines. `to_markdown` gives the page with each such table as a Markdown table.

To keep memory low, hand the page over a row at a time from the top instead, and ocrleaf never holds the gray page. `push_row` takes 8-bit gray rows, and `push_bits` takes packed 1-bit rows as PDF images and fax decoders give them:

```rust
let mut reader = ocrleaf::Reader::new(width, height, Some(300), &options)?;
for row in rows {
    reader.push_row(row)?;
}
let text = reader.finish()?;
```

`Limits` bounds the memory, 20 MiB by default, along with the pixels and the work of a page. A page past a bound fails with `ErrorKind::LimitExceeded` instead of running on. The full API is on [docs.rs](https://docs.rs/ocrleaf).

## What it reads

ocrleaf is for printed, structured documents: office documents exported to PDF and their scans, with skew, low resolution, columns, and tables. It reads Korean, Chinese in simplified and traditional forms, Japanese, and English, and turns pages that lie sideways or upside down. Photos, logos, and charts on a page are skipped rather than read as text. Handwriting and photographs of pages are not its goal.

## Contributing and security

Contributions are welcome. [CONTRIBUTING.md](https://github.com/mathbook3948/ocrleaf/blob/main/.github/CONTRIBUTING.md) covers setup, checks, and commit style. Design decisions are in [docs](https://github.com/mathbook3948/ocrleaf/blob/main/docs/README.md), and changes are in the [changelog](https://github.com/mathbook3948/ocrleaf/blob/main/CHANGELOG.md).

If you find an image that makes ocrleaf panic, hang, or run past its memory bound, report it privately through [vulnerability reporting](https://github.com/mathbook3948/ocrleaf/security/advisories/new) as [SECURITY.md](https://github.com/mathbook3948/ocrleaf/blob/main/.github/SECURITY.md) describes, not in a public issue.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/mathbook3948/ocrleaf/blob/main/LICENSE-APACHE))
- MIT license ([LICENSE-MIT](https://github.com/mathbook3948/ocrleaf/blob/main/LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
