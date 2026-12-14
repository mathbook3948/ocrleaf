use super::*;

fn gradient() -> GrayImage {
    let mut image = GrayImage::filled(17, 5, 0);
    for (index, pixel) in image.pixels.iter_mut().enumerate() {
        *pixel = (index * 3 % 256) as u8;
    }
    image
}

#[test]
fn encode_then_decode_round_trips() {
    let image = gradient();
    let bytes = encode_png(&image).unwrap();
    assert_eq!(decode_png(&bytes).unwrap(), image);
}

#[test]
fn encoding_twice_gives_the_same_bytes() {
    let image = gradient();
    assert_eq!(encode_png(&image).unwrap(), encode_png(&image).unwrap());
}

#[test]
fn garbage_is_an_error() {
    assert!(decode_png(b"not a png").is_err());
}

#[test]
fn color_png_is_refused() {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 1, 1);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[1, 2, 3]).unwrap();
    writer.finish().unwrap();
    assert!(decode_png(&bytes).is_err());
}
