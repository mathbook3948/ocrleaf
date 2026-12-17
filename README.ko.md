# ocrleaf

[![CI](https://github.com/mathbook3948/ocrleaf/actions/workflows/check.yml/badge.svg)](https://github.com/mathbook3948/ocrleaf/actions/workflows/check.yml)
[![Crates.io](https://img.shields.io/crates/v/ocrleaf.svg)](https://crates.io/crates/ocrleaf)
[![Documentation](https://docs.rs/ocrleaf/badge.svg)](https://docs.rs/ocrleaf)
[![License](https://img.shields.io/crates/l/ocrleaf)](#라이선스)

[English](README.md) | 한국어

학습된 모델 없이 인쇄 문서를 읽는 순수 Rust OCR 엔진입니다.

오피스 문서를 PDF로 내보낸 페이지나 그 스캔본 같은 이미지에서 텍스트를 읽고, 줄을 읽는 순서대로 돌려줍니다. 단어마다 위치와 신뢰도도 함께 붙습니다. 한국어, 중국어, 일본어, 영어를 먼저 지원합니다. 오픈 폰트로 만든 템플릿과 글자를 비교해서 알아보기 때문에 따로 받거나 돌릴 신경망이 없습니다. 의존하는 크레이트가 하나도 없고, 한 페이지를 20 MiB 안의 메모리로 읽습니다. 스캔한 PDF 페이지를 읽을 때 [pdfleaf](https://crates.io/crates/pdfleaf)가 이 엔진을 씁니다.

출판된 논문의 일부를 300 dpi로 렌더링한 그림과, ocrleaf가 그 그림에서 읽은 텍스트를 손대지 않고 그대로 보여 드립니다.

<img src="https://raw.githubusercontent.com/mathbook3948/ocrleaf/main/.github/assets/tidyverse-summary.png" alt="논문 Welcome to the Tidyverse의 Summary 섹션에 있는 세 문단. 세리프 폰트로 조판되어 있습니다" width="720">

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

예시 논문은 Wickham 외, "Welcome to the Tidyverse", Journal of Open Source Software, 2019([doi:10.21105/joss.01686](https://doi.org/10.21105/joss.01686))이고 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) 라이선스입니다. 원본 파일과 이 예시를 다시 만드는 스크립트는 [.github/assets](https://github.com/mathbook3948/ocrleaf/tree/main/.github/assets)에 있습니다.

아직 초기 버전이라 1.0 전까지 정확도와 API가 바뀔 수 있습니다.

## 설치

```bash
cargo add ocrleaf
```

Rust 1.100 이상이 필요합니다. 저장소를 클론하면 명령줄 예제로 바로 써 볼 수 있습니다. 예제는 바이너리 PGM 이미지를 받으니 ImageMagick 등으로 먼저 바꿔 주세요.

```bash
git clone https://github.com/mathbook3948/ocrleaf
cd ocrleaf
magick page.png page.pgm
cargo run --release --example read_pgm -- page.pgm 300
```

마지막 인자는 이미지 해상도(dpi)입니다.

## 사용법

이미지 디코더가 준 8비트 그레이 픽셀을 `read_gray`에 넘깁니다. 0이 검은색, 255가 흰색입니다.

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

해상도 자리에 `None`을 넘기면 300 dpi로 보고 읽습니다. 위치는 넘긴 이미지의 픽셀 좌표입니다. `Text`에는 줄 말고도 표 테두리나 밑줄 같은 페이지의 직선, 페이지를 바로 세우는 회전 각도, 줄의 기울기가 들어 있습니다.

메모리를 더 아끼려면 페이지를 위에서부터 한 행씩 넘기면 됩니다. 이렇게 하면 ocrleaf가 그레이 페이지 전체를 메모리에 올리지 않습니다. `push_row`는 8비트 그레이 행을, `push_bits`는 PDF 이미지나 팩스 디코더가 내놓는 1비트 행을 받습니다.

```rust
let mut reader = ocrleaf::Reader::new(width, height, Some(300), &options)?;
for row in rows {
    reader.push_row(row)?;
}
let text = reader.finish()?;
```

`Limits`로 메모리(기본 20 MiB), 픽셀 수, 작업량의 한도를 정합니다. 한도를 넘는 페이지는 계속 돌지 않고 `ErrorKind::LimitExceeded` 오류로 끝납니다. 전체 API는 [docs.rs](https://docs.rs/ocrleaf)에 있습니다.

## 읽을 수 있는 문서

오피스 문서를 PDF로 내보낸 페이지와 그 스캔본처럼 인쇄된 정형 문서를 대상으로 합니다. 기울어진 페이지, 낮은 해상도, 여러 단, 표도 읽습니다. 한국어, 중국어(간체와 번체), 일본어, 영어를 읽고, 옆으로 눕거나 뒤집힌 페이지는 바로 세워서 읽습니다. 페이지 안의 사진, 로고, 차트는 텍스트로 읽지 않고 건너뜁니다. 손글씨와 종이를 찍은 사진은 목표로 하지 않습니다.

## 기여와 보안

기여는 언제나 환영합니다. 개발 환경 준비, 검사, 커밋 규칙은 [CONTRIBUTING.md](https://github.com/mathbook3948/ocrleaf/blob/main/.github/CONTRIBUTING.md)에 있습니다. 설계 결정은 [docs](https://github.com/mathbook3948/ocrleaf/blob/main/docs/README.md), 변경 내역은 [CHANGELOG](https://github.com/mathbook3948/ocrleaf/blob/main/CHANGELOG.md)에서 볼 수 있습니다.

ocrleaf가 패닉하거나, 멈추거나, 메모리 한도를 넘게 만드는 이미지를 발견했다면 공개 이슈 대신 [SECURITY.md](https://github.com/mathbook3948/ocrleaf/blob/main/.github/SECURITY.md)에 안내된 대로 [비공개 취약점 제보](https://github.com/mathbook3948/ocrleaf/security/advisories/new)를 이용해 주세요.

## 라이선스

다음 두 라이선스 중 원하는 쪽을 골라 쓸 수 있습니다.

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/mathbook3948/ocrleaf/blob/main/LICENSE-APACHE))
- MIT license ([LICENSE-MIT](https://github.com/mathbook3948/ocrleaf/blob/main/LICENSE-MIT))

따로 밝히지 않는 한, ocrleaf에 넣으려고 보낸 기여는 Apache-2.0 라이선스의 정의에 따라 추가 조건 없이 위 두 라이선스로 제공됩니다.
