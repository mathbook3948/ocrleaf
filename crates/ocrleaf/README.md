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

### A Korean document

The first articles of the Constitution of the Republic of Korea, typeset in Nanum Myeongjo and rendered at 300 dpi. Nanum Myeongjo is not one of the fonts ocrleaf's templates are made from.

<img src="https://raw.githubusercontent.com/mathbook3948/ocrleaf/main/.github/assets/korean.png" alt="Chapter 1, Articles 1 to 6, of the Constitution of the Republic of Korea in a Korean serif font" width="560">

```text
대한민국헌법
제 1장 총강
제1조
대한민국은 민주공화국이다.
대한민국의 주권은 국민에게 있고, 모든 권력은 국민으로부터 나온다.
제2조
대한민국의 국민이 되는 요건은 법률로 정한다.
국가는 법률이 정하는 바에 의하여 재외국민을 보호할 의무를 친다.
제3조
대한민국의 영토는 한반도와 그 부속도서로 한다.
제4조
대한민국은 동일을 지향하며, 자유민주적 기본질서에 입각한 평화적 동일정책을 수립하고 이를 추
진한다.
제5조
대한민국은 국제평화의 유지에 노력하고 침략적 전쟁을 부인한다.
국군은 국가의 안전보장과 국토방위의 신성한 의무를 수행함을 사명으로 하며, 그 정지적 중립
정은 준수된다.
제6조
헌법에 의하여 체결 · 공포된 조약과 일반적으로 승인된 국제법규는 국내법과 같은 효력을 가
친다.
외국인은 국제법과 조약이 정하는 바에 의하여 그 지위가 보장된다.
```

Most lines come out right, but a few syllables are misread where they differ from another by one stroke: 통일 reads as 동일, 진다 as 친다, 정치 as 정지, and 중립성 as 중립정. The circled paragraph numbers ① and ② are dropped.

### A table

A table from a published paper, rendered at 300 dpi.

<img src="https://raw.githubusercontent.com/mathbook3948/ocrleaf/main/.github/assets/table.png" alt="A table with two columns, CSV file name and Description, between horizontal rules" width="600">

```text
BCA/VT returns CSV files containing the CUB indices output (Table 1).
Table 1: Explanation of the CSV output files from BCAWT. (Abbreviations)
CSV file name
Description
A「CG
contains ; gene id, GC, GCI, GC2, GC3,
GC12, AT, AT3 A3, T3, C3, G3, GR /Y,
AROMO and, Gene Length
CA RSCU
contains ; each RSCU result for each
codon in each genes
CA RSCUcodons
contains ; correspondence analysis first 4
axis for each codon
CA_RSCUgenes
contains ; correspondence analysis first 4
axis for each gene
CAl
contains ; gene id and CAl index
ENc
contains ; gene id and ENc index.
P2-index
contains ; gene id and P2 index
optimal codons
contains; putative optimal codons
detected
```

ocrleaf reads a table one cell to a line, from left to right and top to bottom, and does not rebuild its grid. The rules of the table come back separately in `Text::rules`, and every word has its box, so a caller can put the cells back in place. Here a few letters are misread, such as BCAWT as `BCA/VT`, CAI as `CAl`, and GRAVY as `GR /Y`, and most underscores in names like `CA_RSCU` are lost.

### A skewed scan

Two paragraphs of a published paper rendered at 200 dpi, then turned 2.5 degrees, blurred, and given noise, the way a page fed crooked through a scanner looks.

<img src="https://raw.githubusercontent.com/mathbook3948/ocrleaf/main/.github/assets/scan.png" alt="Two paragraphs of English text, tilted slightly and grainy like a scan" width="720">

```text
At a high level, the tidyverse is a language for solving data science challenges with R code lts
primary goal is to facilitate a conversation between a human and a computer about da■ Less
abstractly, the tidyverse is a collection of R packages that share a high-level design philosophy
and low-level grammar and data structures, so that leaming one package makes it easier to
leam the next
The tidyverse encompasses the repeated tasks at the heart of every data science project:
data import, tidying, manipulation visualisation, and programming. We expect that almost
every project will use multiple domain-specific packages outside of the tidyverse: our goal
is to provide toolin for the most common challenæs; not to solve evew oossible problem
```

ocrleaf measures the tilt as 2.5 degrees and reads each line straight across, but the blur and noise cost letters and periods: `lts` for Its, `leaming` for learning, `toolin` and `challenæs` for tooling and challenges, `evew oossible` for every possible, and a `■` for the end of data.

The Korean text is a public work, free to use under Article 7 of the Korean Copyright Act, taken from [legalize-kr](https://github.com/legalize-kr/legalize-kr). The table is from "BCAWT: Automated tool for codon usage bias analysis for molecular evolution" by Anwar, Journal of Open Source Software, 2019 ([doi:10.21105/joss.01500](https://doi.org/10.21105/joss.01500)), and the paragraphs are from "Welcome to the Tidyverse" by Wickham et al., Journal of Open Source Software, 2019 ([doi:10.21105/joss.01686](https://doi.org/10.21105/joss.01686)), both under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The files and the script that remakes these examples are in [.github/assets](https://github.com/mathbook3948/ocrleaf/tree/main/.github/assets).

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
