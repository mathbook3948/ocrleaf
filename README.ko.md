# ocrleaf

[![CI](https://github.com/mathbook3948/ocrleaf/actions/workflows/check.yml/badge.svg)](https://github.com/mathbook3948/ocrleaf/actions/workflows/check.yml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#라이선스)

[English](README.md) | 한국어

학습된 모델 없이 인쇄 문서를 읽는 순수 Rust OCR 엔진입니다.

ocrleaf는 오피스 문서를 PDF로 내보낸 페이지나 그 스캔본 같은 이미지에서 텍스트를 읽습니다. 한국어, 중국어, 일본어, 영어를 먼저 지원합니다. 오픈 폰트로 미리 만든 템플릿과 글자를 비교해서 알아보는 방식이라 따로 받거나 돌릴 신경망이 없고, 한 페이지를 20 MB 안의 메모리로 읽는 것을 목표로 합니다.

아직 초기 버전이라 1.0 전까지 정확도와 API가 바뀔 수 있습니다.

## 설치

```bash
cargo add ocrleaf
```

## 사용법

페이지의 행을 위에서부터 하나씩 넘기고, 마지막 행까지 넘기면 텍스트를 읽습니다. 행은 0이 검은색이고 255가 흰색인 8비트 그레이일 수도 있고, PDF가 저장하는 대로 0이 검은색이고 1이 흰색인 1비트일 수도 있습니다. ocrleaf는 그레이 페이지 전체를 메모리에 올리지 않습니다.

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

`Text`에는 다음이 들어 있습니다.

- 읽는 순서대로 나열한 줄. 줄마다 단어와 단어의 상자(입력 이미지의 픽셀 좌표), 0부터 1까지의 신뢰도가 있습니다.
- 표 테두리나 밑줄 같은 페이지의 직선. 같은 픽셀 좌표의 선분으로 줍니다.
- 페이지를 바로 세우는 회전 각도와 줄의 기울기

`Reader::new`는 이미지의 해상도(dpi)를 받으며, `None`을 주면 300 dpi로 읽습니다. 이미 메모리에 있는 페이지는 `read_gray`로 읽습니다. `Limits`로 메모리(기본 20 MiB)와 컴포넌트 수, 작업량, 픽셀 수를 제한할 수 있고, 한도를 넘는 페이지는 계속 처리하지 않고 오류로 끝납니다. 다만 컴포넌트가 한도나 메모리가 감당하는 수보다 많은 페이지는 가장 큰 컴포넌트부터 읽습니다.

파일로 먼저 써 보려면 바이너리 PGM 이미지에 예제를 실행하세요.

```bash
cargo run --release --example read_pgm -- page.pgm 300
```

## 기여와 보안

기여는 언제나 환영합니다. 개발 환경 준비, 검사, 커밋 규칙은 [CONTRIBUTING.md](https://github.com/mathbook3948/ocrleaf/blob/main/.github/CONTRIBUTING.md)에 있습니다. 설계 결정은 [docs](https://github.com/mathbook3948/ocrleaf/blob/main/docs/README.md), 변경 내역은 [CHANGELOG](https://github.com/mathbook3948/ocrleaf/blob/main/CHANGELOG.md)에서 볼 수 있습니다.

ocrleaf가 패닉하거나, 멈추거나, 메모리 한도를 넘게 만드는 이미지를 발견했다면 공개 이슈 대신 [SECURITY.md](https://github.com/mathbook3948/ocrleaf/blob/main/.github/SECURITY.md)에 안내된 대로 [비공개 취약점 제보](https://github.com/mathbook3948/ocrleaf/security/advisories/new)를 이용해 주세요.

## 라이선스

다음 두 라이선스 중 원하는 쪽을 골라 쓸 수 있습니다.

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/mathbook3948/ocrleaf/blob/main/LICENSE-APACHE))
- MIT license ([LICENSE-MIT](https://github.com/mathbook3948/ocrleaf/blob/main/LICENSE-MIT))

따로 밝히지 않는 한, ocrleaf에 넣으려고 보낸 기여는 Apache-2.0 라이선스의 정의에 따라 추가 조건 없이 위 두 라이선스로 제공됩니다.
