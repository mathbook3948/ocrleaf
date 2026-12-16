#!/usr/bin/env python3
"""Remake the README example: part of the first page of tidyverse.pdf and its text.

Run from the repository root:

    python3 .github/assets/showcase.py

tidyverse.pdf is "Welcome to the Tidyverse" by Wickham et al., Journal of Open
Source Software 4(43), 1686 (2019), https://doi.org/10.21105/joss.01686,
released under CC BY 4.0 and kept here unchanged.

The script renders the first page at 300 dpi in gray with `pdftoppm` from
Poppler, cuts out the three paragraphs of its Summary with `convert` from
ImageMagick into tidyverse-summary.png, and prints the text that the
`read_pgm` example reads from that picture. Both READMEs must hold that text
unedited in their example block, which `mise run check` checks, so paste it in
when it changes.
"""

import pathlib
import subprocess
import sys
import tempfile

ASSETS = pathlib.Path(__file__).resolve().parent
ROOT = ASSETS.parent.parent
PDF = ASSETS / "tidyverse.pdf"
PNG = ASSETS / "tidyverse-summary.png"
DPI = "300"
CROP = "1760x1150+640+2040"


def main():
    with tempfile.TemporaryDirectory() as scratch:
        page = pathlib.Path(scratch) / "page"
        subprocess.run(
            ["pdftoppm", "-gray", "-png", "-r", DPI, "-f", "1", "-l", "1", "-singlefile", str(PDF), str(page)],
            check=True,
        )
        subprocess.run(
            [
                "convert", str(page.with_suffix(".png")), "-crop", CROP, "+repage",
                "-type", "Grayscale", "-depth", "8", "-strip", str(PNG),
            ],
            check=True,
        )
        pgm = pathlib.Path(scratch) / "summary.pgm"
        subprocess.run(["convert", str(PNG), str(pgm)], check=True)
        text = subprocess.run(
            ["cargo", "run", "--quiet", "--release", "--example", "read_pgm", "--", str(pgm), DPI],
            cwd=ROOT,
            check=True,
            capture_output=True,
            text=True,
        ).stdout
    sys.stdout.write(text)


if __name__ == "__main__":
    main()
