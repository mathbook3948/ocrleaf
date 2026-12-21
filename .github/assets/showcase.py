#!/usr/bin/env python3
"""Remake the README examples: three page pictures and the text ocrleaf reads.

Run from the repository root:

    python3 .github/assets/showcase.py

The sources:

- constitution.pdf holds Chapter 1, Articles 1 to 6, of the Constitution of
  the Republic of Korea, a public work free to use under Article 7 of the
  Korean Copyright Act, as published by legalize-kr
  (https://github.com/legalize-kr/legalize-kr). It was typeset from
  constitution.html in Nanum Myeongjo (SIL Open Font License) and printed to
  PDF with Chromium.
- bcawt.pdf is "BCAWT: Automated tool for codon usage bias analysis for
  molecular evolution" by Anwar, Journal of Open Source Software 4(42), 1500
  (2019), https://doi.org/10.21105/joss.01500, under CC BY 4.0, kept unchanged.
- tidyverse.pdf is "Welcome to the Tidyverse" by Wickham et al., Journal of
  Open Source Software 4(43), 1686 (2019), https://doi.org/10.21105/joss.01686,
  under CC BY 4.0, kept unchanged.

The script renders each page in gray with `pdftoppm` from Poppler, cuts and
degrades it with `convert` from ImageMagick into a PNG here, and prints the
text that the `read_pgm` example reads from each PNG. Both READMEs must hold
each text unedited in a text block, which `mise run check` checks, so paste
them in when they change. The scan example adds noise from a fixed seed, so
running the script again with the same ImageMagick gives the same picture.
"""

import pathlib
import subprocess
import sys
import tempfile

ASSETS = pathlib.Path(__file__).resolve().parent
ROOT = ASSETS.parent.parent

EXAMPLES = [
    ("constitution.pdf", 1, "300", ["-trim", "+repage", "-bordercolor", "white", "-border", "40"], "korean.png"),
    ("bcawt.pdf", 2, "300", ["-crop", "1800x1060+600+760", "+repage"], "table.png"),
    (
        "tidyverse.pdf",
        1,
        "200",
        [
            "-crop", "1180x322+425+1360", "+repage", "-bordercolor", "white", "-border", "10",
            "-background", "white", "-rotate", "2.5", "+repage", "-blur", "0x0.7",
            "-seed", "1", "-attenuate", "0.6", "+noise", "Gaussian",
        ],
        "scan.png",
    ),
]


def main():
    with tempfile.TemporaryDirectory() as scratch:
        scratch = pathlib.Path(scratch)
        for pdf, page, dpi, steps, png in EXAMPLES:
            rendered = scratch / "page"
            subprocess.run(
                ["pdftoppm", "-gray", "-png", "-r", dpi, "-f", str(page), "-l", str(page), "-singlefile",
                 str(ASSETS / pdf), str(rendered)],
                check=True,
            )
            subprocess.run(
                ["convert", str(rendered.with_suffix(".png")), *steps,
                 "-colorspace", "Gray", "-depth", "8", "-strip", str(ASSETS / png)],
                check=True,
            )
            pgm = scratch / "page.pgm"
            subprocess.run(["convert", str(ASSETS / png), str(pgm)], check=True)
            text = subprocess.run(
                ["cargo", "run", "--quiet", "--release", "--example", "read_pgm", "--", str(pgm), dpi],
                cwd=ROOT,
                check=True,
                capture_output=True,
                text=True,
            ).stdout
            sys.stdout.write(f"--- {png} at {dpi} dpi\n{text}\n")


if __name__ == "__main__":
    main()
