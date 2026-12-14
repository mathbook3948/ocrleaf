# Changelog

All notable changes to `ocrleaf` are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html). A released section's heading is exactly `## <version>`, such as `## 0.1.0`.

## Unreleased

### Added

- Internal page stages for streaming input, adaptive binarization, connected components, rules, skew, and text lines, with no public API yet.
- A `build` feature, off by default, that exposes the feature extractor and the template file format to the repository tool that builds the character templates.
