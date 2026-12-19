//! Prints the text of a binary gray image (PGM, P5) as Markdown, for example:
//! `cargo run --release --example read_pgm -- page.pgm 300`
//!
//! The second argument is the resolution in dots per inch and is optional. Any image can be
//! turned into such a file with, for example, `magick page.png page.pgm`.

use std::error::Error;

struct Pgm {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}

fn skip_blanks(bytes: &[u8], mut at: usize) -> usize {
    loop {
        match bytes.get(at) {
            Some(b'#') => {
                while bytes.get(at).is_some_and(|&byte| byte != b'\n') {
                    at += 1;
                }
            }
            Some(byte) if byte.is_ascii_whitespace() => at += 1,
            _ => return at,
        }
    }
}

fn number(bytes: &[u8], at: usize) -> Result<(usize, usize), Box<dyn Error>> {
    let start = skip_blanks(bytes, at);
    let end = bytes[start..]
        .iter()
        .position(|byte| !byte.is_ascii_digit())
        .map_or(bytes.len(), |length| start + length);
    let text = std::str::from_utf8(&bytes[start..end])?;
    Ok((text.parse()?, end))
}

fn parse(bytes: &[u8]) -> Result<Pgm, Box<dyn Error>> {
    if !bytes.starts_with(b"P5") {
        return Err("not a binary PGM file, which starts with P5".into());
    }
    let (width, at) = number(bytes, 2)?;
    let (height, at) = number(bytes, at)?;
    let (maxval, at) = number(bytes, at)?;
    if maxval == 0 || maxval > 255 {
        return Err("only 8-bit PGM files are read".into());
    }
    let start = at + 1;
    let length = width.checked_mul(height).ok_or("the image is too large")?;
    let raster = bytes
        .get(start..start.saturating_add(length))
        .ok_or("the file ends before the last pixel")?;
    let pixels = raster
        .iter()
        .map(|&pixel| (usize::from(pixel) * 255 / maxval) as u8)
        .collect();
    Ok(Pgm {
        width,
        height,
        pixels,
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1);
    let path = arguments.next().ok_or("usage: read_pgm <file.pgm> [dpi]")?;
    let dpi: Option<u32> = arguments.next().map(|value| value.parse()).transpose()?;
    let image = parse(&std::fs::read(&path)?)?;
    let text = ocrleaf::read_gray(
        image.width,
        image.height,
        dpi,
        &image.pixels,
        &ocrleaf::Options::default(),
    )?;
    println!("{}", text.to_markdown());
    eprintln!(
        "{} lines, {} rules, turned {} degrees, skewed {:.1} degrees",
        text.lines.len(),
        text.rules.len(),
        text.rotation,
        text.skew
    );
    Ok(())
}
