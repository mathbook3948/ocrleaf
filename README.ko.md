# ocrleaf

[![CI](https://github.com/mathbook3948/ocrleaf/actions/workflows/check.yml/badge.svg)](https://github.com/mathbook3948/ocrleaf/actions/workflows/check.yml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#라이선스)

[English](README.md) | 한국어

학습된 모델 없이 인쇄 문서를 읽는 순수 Rust OCR 엔진입니다.

ocrleaf는 오피스 문서를 PDF로 내보낸 페이지나 그 스캔본 같은 이미지에서 텍스트를 읽습니다. 한국어, 중국어, 일본어, 영어를 먼저 지원합니다. 오픈 폰트로 미리 만든 템플릿과 글자를 비교해서 알아보는 방식이라 따로 받거나 돌릴 신경망이 없고, 한 페이지를 20 MB 안의 메모리로 읽는 것을 목표로 합니다.

아직 개발 중이며 릴리스된 버전은 없습니다.

## 기여와 보안

기여는 언제나 환영합니다. 개발 환경 준비, 검사, 커밋 규칙은 [CONTRIBUTING.md](https://github.com/mathbook3948/ocrleaf/blob/main/.github/CONTRIBUTING.md)에 있습니다. 설계 결정은 [docs](https://github.com/mathbook3948/ocrleaf/blob/main/docs/README.md), 변경 내역은 [CHANGELOG](https://github.com/mathbook3948/ocrleaf/blob/main/CHANGELOG.md)에서 볼 수 있습니다.

ocrleaf가 패닉하거나, 멈추거나, 메모리 한도를 넘게 만드는 이미지를 발견했다면 공개 이슈 대신 [SECURITY.md](https://github.com/mathbook3948/ocrleaf/blob/main/.github/SECURITY.md)에 안내된 대로 [비공개 취약점 제보](https://github.com/mathbook3948/ocrleaf/security/advisories/new)를 이용해 주세요.

## 라이선스

다음 두 라이선스 중 원하는 쪽을 골라 쓸 수 있습니다.

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/mathbook3948/ocrleaf/blob/main/LICENSE-APACHE))
- MIT license ([LICENSE-MIT](https://github.com/mathbook3948/ocrleaf/blob/main/LICENSE-MIT))

따로 밝히지 않는 한, ocrleaf에 넣으려고 보낸 기여는 Apache-2.0 라이선스의 정의에 따라 추가 조건 없이 위 두 라이선스로 제공됩니다.
