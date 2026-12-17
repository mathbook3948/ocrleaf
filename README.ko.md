# ocrleaf

[![CI](https://github.com/mathbook3948/ocrleaf/actions/workflows/check.yml/badge.svg)](https://github.com/mathbook3948/ocrleaf/actions/workflows/check.yml)
[![Crates.io](https://img.shields.io/crates/v/ocrleaf.svg)](https://crates.io/crates/ocrleaf)
[![Documentation](https://docs.rs/ocrleaf/badge.svg)](https://docs.rs/ocrleaf)
[![License](https://img.shields.io/crates/l/ocrleaf)](#라이선스)

[English](README.md) | 한국어

학습된 모델 없이 인쇄 문서를 읽는 순수 Rust OCR 엔진입니다.

오피스 문서를 PDF로 내보낸 페이지나 그 스캔본 같은 이미지에서 텍스트를 읽고, 줄을 읽는 순서대로 돌려줍니다. 단어마다 위치와 신뢰도도 함께 붙습니다. 한국어, 중국어, 일본어, 영어를 먼저 지원합니다. 오픈 폰트로 만든 템플릿과 글자를 비교해서 알아보기 때문에 따로 받거나 돌릴 신경망이 없습니다. 의존하는 크레이트가 하나도 없고, 한 페이지를 20 MiB 안의 메모리로 읽습니다.

아직 초기 버전이라 1.0 전까지 정확도와 API가 바뀔 수 있습니다.

## 예시

아래 그림마다 ocrleaf가 읽은 텍스트를 틀린 곳까지 손대지 않고 그대로 붙였습니다.

### 한국어 문서

대한민국헌법 앞부분을 나눔명조로 조판해 300 dpi로 렌더링했습니다. 나눔명조는 ocrleaf 템플릿을 만들 때 쓴 폰트가 아닙니다.

<img src="https://raw.githubusercontent.com/mathbook3948/ocrleaf/main/.github/assets/korean.png" alt="대한민국헌법 제1장 제1조부터 제6조까지. 명조 계열 폰트로 조판되어 있습니다" width="560">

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

대부분의 줄은 맞게 읽지만, 획 하나 차이인 글자를 몇 개 틀립니다. 통일을 '동일'로, 진다를 '친다'로, 정치를 '정지'로, 중립성을 '중립정'으로 읽습니다. 항 번호 ①, ②는 빠집니다.

### 표

출판된 논문에 실린 표를 300 dpi로 렌더링했습니다.

<img src="https://raw.githubusercontent.com/mathbook3948/ocrleaf/main/.github/assets/table.png" alt="CSV file name과 Description 두 열로 된 표. 위아래에 가로줄이 있습니다" width="600">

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

ocrleaf는 표를 왼쪽에서 오른쪽, 위에서 아래 순서로 한 칸씩 한 줄에 읽고, 표 모양은 다시 짜 주지 않습니다. 대신 표의 선은 `Text::rules`에 따로 들어 있고 단어마다 위치가 있으니, 호출하는 쪽에서 칸을 제자리에 돌려놓을 수 있습니다. 이 예시에서는 BCAWT를 `BCA/VT`로, CAI를 `CAl`로, GRAVY를 `GR /Y`로 읽는 등 몇 글자를 틀리고, `CA_RSCU` 같은 이름의 밑줄을 대부분 빠뜨립니다.

### 기울어진 스캔

출판된 논문의 두 문단을 200 dpi로 렌더링한 뒤, 스캐너에 비뚤게 들어간 페이지처럼 2.5도 돌리고 흐림과 노이즈를 넣었습니다.

<img src="https://raw.githubusercontent.com/mathbook3948/ocrleaf/main/.github/assets/scan.png" alt="살짝 기울고 거친 스캔처럼 보이는 영어 두 문단" width="720">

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

기울기를 2.5도로 재서 줄마다 똑바로 읽지만, 흐림과 노이즈 때문에 글자와 마침표를 꽤 놓칩니다. Its를 `lts`로, learning을 `leaming`으로, every possible을 `evew oossible`로 읽고, tooling과 challenges를 `toolin`, `challenæs`로 읽으며, data 끝부분은 `■`가 됩니다.

한국어 예시는 저작권법 제7조에 따라 자유롭게 쓸 수 있는 법령으로, [legalize-kr](https://github.com/legalize-kr/legalize-kr)에서 가져왔습니다. 표는 Anwar, "BCAWT: Automated tool for codon usage bias analysis for molecular evolution", Journal of Open Source Software, 2019([doi:10.21105/joss.01500](https://doi.org/10.21105/joss.01500))에서, 두 문단은 Wickham 외, "Welcome to the Tidyverse", Journal of Open Source Software, 2019([doi:10.21105/joss.01686](https://doi.org/10.21105/joss.01686))에서 가져왔고, 두 논문 모두 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) 라이선스입니다. 원본 파일과 이 예시들을 다시 만드는 스크립트는 [.github/assets](https://github.com/mathbook3948/ocrleaf/tree/main/.github/assets)에 있습니다.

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
