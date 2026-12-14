# References

Lists the papers the stages are built from and the rule for every other source.

## Background

ocrleaf is written fresh from published methods and from the behavior of real pages. The papers below explain methods, and no code from any implementation is taken.

## Decisions

- Sauvola and Pietikainen, "Adaptive document image binarization", Pattern Recognition 33 (2000), gives the local threshold of binarization.
- Shafait, Keysers, and Breuel, "Efficient implementation of local adaptive thresholding techniques using integral images", Document Recognition and Retrieval XV (2008), gives the form with sums and sums of squares that binarization streams over a band of rows.
- Baird, "The skew angle of printed documents", Proceedings of the SPIE Hybrid Image and Signal Processing (1987), and the projection profile method of Postl before it, give skew estimation.
- Nagy and Seth, "Hierarchical representation of optically scanned documents", Proceedings of the International Conference on Pattern Recognition (1984), gives the recursive cut that orders lines and splits columns.
- Fukunaga, "Introduction to Statistical Pattern Recognition", Academic Press (1990), gives linear discriminant analysis and the whitening of the within-class covariance.
- Liu, "Normalization-cooperated gradient feature extraction for handwritten character recognition", IEEE Transactions on Pattern Analysis and Machine Intelligence 29 (2007), gives the gradient feature, its decomposition onto two directions, and the Gaussian sampling.
- Liu, Nakashima, Sako, and Fujisawa, "Handwritten digit recognition: benchmarking of state-of-the-art techniques", Pattern Recognition 36 (2003), gives the 8-direction decomposition and the square root of the feature.
- The character set takes its hanzi from the ICU conversion tables `ibm-1383_P110-1999` for GB 2312, `windows-950-2000` for Big5, and `ibm-954_P101-2007` for JIS X 0208, fetched from the ICU 76.1 release on GitHub under the Unicode license and pinned by SHA-256 in `crates/xtask/src/charset.rs`.
- Tesseract is cited only for the known practice of enlarging low-resolution input before binarization.
- GPL and AGPL engines, such as GOCR and Ocrad, are understood only through their documentation and observed behavior, and their code is never read.
- Engines under permissive licenses are not translated either, so every stage is written from the method description.

## Open

None
