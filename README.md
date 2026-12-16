# ocrleaf

[![CI](https://github.com/mathbook3948/ocrleaf/actions/workflows/check.yml/badge.svg)](https://github.com/mathbook3948/ocrleaf/actions/workflows/check.yml)
[![Crates.io](https://img.shields.io/crates/v/ocrleaf.svg)](https://crates.io/crates/ocrleaf)
[![Documentation](https://docs.rs/ocrleaf/badge.svg)](https://docs.rs/ocrleaf)
[![License](https://img.shields.io/crates/l/ocrleaf)](#license)

English | [한국어](https://github.com/mathbook3948/ocrleaf/blob/main/README.ko.md)

An OCR engine in pure Rust for printed documents, with no trained model.

ocrleaf reads the text of page images, such as office documents exported to PDF and their scans, and gives back the lines in reading order with a box and a confidence for every word. It is built for Korean, Chinese, Japanese, and English first. Characters are recognized by comparing them with templates made from open fonts, so there is no neural network to download or run. The crate has no dependencies, and it reads a page within 20 MiB of memory. [pdfleaf](https://crates.io/crates/pdfleaf) uses it to read scanned PDF pages.

Part of a published paper, rendered at 300 dpi, and the text ocrleaf reads from that picture, unedited:

<img src="https://raw.githubusercontent.com/mathbook3948/ocrleaf/main/.github/assets/tidyverse-summary.png" alt="Three paragraphs from the Summary of the paper Welcome to the Tidyverse, set in a serif font" width="720">

```text
At a high level, the tidyverse is a language for solving data science challenges with R code. lts
primary goal is to facilitate a conversation between a human and a computer about data. Less
abstractly, the tidyverse is a collection of R packages that share a high-level design philosophy
and low-level grammar and data structures, so that learning one package makes it easier to
learn the next.
The tidyverse encompasses the repeated tasks at the heart of every data science project:
data import, tidying, manipulation, visualisation, and programming. We expect that almost
every project will use multiple domain-specific packages outside of the tidyverse: our goal
is to provide tooling for the most common challenges; not to solve every possible problem.
Notably, the tidyverse doesn’t include tools for statistical modelling or communication. These
toolkits are critical for data science, but are so large that they merit separate treatment. The
tidyverse package allows users to install all tidyverse packages with a single command.
There are a number of projects that are similar in scope to the tidyverse. The closest is perhaps
Bioconductor (Gentleman et al., 2004; Huber et al., 2015), which provides an ecosystem of
packages that support the analysis of high-throughput genomic data. The tidyverse has similar
goals to R itself, but any comparison to the R Project (R Core Team, 2019) is fundamentally
challenging as the tidyverse is written in R, and relies on R for its infrastructure; there is no
tidyverse without Rl That said, the biggest difference is in priorities: base R is highly focussed
on stability, whereas the tidyverse will make breaking changes in the search for better interfaces.
Another closely related project is data.table (Dowle & Srinivasan, 2019), which provides tools
roughly equivalent to the combination of dplyr, tidyr, tibble, and readr. data.table prioritises
```

The paper is "Welcome to the Tidyverse" by Wickham et al., Journal of Open Source Software, 2019 ([doi:10.21105/joss.01686](https://doi.org/10.21105/joss.01686)), under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The file and the script that remakes this example are in [.github/assets](https://github.com/mathbook3948/ocrleaf/tree/main/.github/assets).

ocrleaf is young, and its accuracy and API will still change before 1.0.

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

The resolution may be `None`, which reads the page as 300 dpi. Boxes are in pixels of your image. Besides the lines, `Text` holds the straight rules of the page, such as table borders and underlines, the turn that makes the page upright, and the skew of its lines.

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
