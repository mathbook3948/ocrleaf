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
- Casey and Lecolinet, "A survey of methods and strategies in character segmentation", IEEE Transactions on Pattern Analysis and Machine Intelligence 18 (1996), gives the over-segmentation of a line at the valleys of its vertical projection and the choice of cuts by recognition.
- Wang, Yin, and Liu, "Handwritten Chinese text recognition by integrating multiple contexts", IEEE Transactions on Pattern Analysis and Machine Intelligence 34 (2012), gives the lattice of candidate characters over primitive segments and the path search that adds recognition, geometry, and language scores.
- Otsu, "A threshold selection method from gray-level histograms", IEEE Transactions on Systems, Man, and Cybernetics 9 (1979), gives the two-class threshold that separates the gaps between words from the gaps between characters.
- Ney, Essen, and Kneser, "On structuring probabilistic dependencies in stochastic language modelling", Computer Speech and Language 8 (1994), gives absolute discounting with a backoff to the unigram.
- Chen and Goodman, "An empirical study of smoothing techniques for language modeling", Computer Speech and Language 13 (1999), gives the choice of the discount and the form of the backoff weight.
- The language model counts come from files listed with their repository, commit, path, and SHA-256 in `crates/xtask/lm/sources.tsv`, fetched by `mise run lm`, and only their counts are kept.
- Korean statutes come from `legalize-kr/legalize-kr` at commit `fc088aea8d0078938ac4c519f5cdb4493966c4d8`, whose README states that the statute text is a public work of the Korean government and that the repository structure is MIT.
- Chinese statutes, judicial interpretations, and ministry rules come from `LawRefBook/Laws` at commit `7924c2821c364322a4d082f15871a9b61bf6bd42`, which declares no license, and only the text of laws, regulations, and other legal documents is taken, which Article 5 of the Copyright Law of the People's Republic of China leaves outside copyright.
- Japanese court texts come from `japanese-law-analysis/data_set` at commit `a3fd1764352eaec0b20910c8d8cfe584bf77d87c`, which is under CC0 and states that laws and judgments have no copyright under Article 13 of the Japanese Copyright Act.
- English books come from the `GITenberg` repositories of The Federalist Papers, the Second Treatise of Government, On Liberty, Leviathan, The Principles of Scientific Management, Utilitarianism, the Autobiography of Benjamin Franklin, The Prince, and The Art of War, each pinned by commit in the same list, and each a Project Gutenberg text in the public domain in the United States.
- Traditional variants of the Chinese corpus lines come from the one-to-one preferred mappings of `data/dictionary/STCharacters.txt` in OpenCC `ver.1.1.9`, under Apache-2.0, pinned by SHA-256 `ed1d268e0ad028511dcf5b0089faed0a980ad332449ec11d481ceefde6879f41` in `crates/xtask/src/lm_variants.rs` and never committed.
- The corpus is never committed, only the file `crates/ocrleaf/data/bigram.bin` that counts it into costs.
- Tesseract is cited only for the known practice of enlarging low-resolution input before binarization.
- GPL and AGPL engines, such as GOCR and Ocrad, are understood only through their documentation and observed behavior, and their code is never read.
- Engines under permissive licenses are not translated either, so every stage is written from the method description.

## Open

None
