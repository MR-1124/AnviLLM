//! A picture from the clipboard of a Linux desktop, in the form that Windows gives: a bitmap without
//! its file header.

use std::io::Cursor;

use image::{DynamicImage, ImageFormat, RgbaImage};

/// The file header of a bitmap has this many bytes.
const HEADER: usize = 14;

pub fn picture(also_beside_text: bool) -> Option<Vec<u8>> {
    let mut clipboard = arboard::Clipboard::new().ok()?;
    if !also_beside_text && clipboard.get_text().is_ok_and(|text| !text.is_empty()) {
        return None;
    }
    let copied = clipboard.get_image().ok()?;
    bitmap(copied.width as u32, copied.height as u32, copied.bytes.into_owned())
}

fn bitmap(width: u32, height: u32, pixels: Vec<u8>) -> Option<Vec<u8>> {
    // Without transparency, as from a screen.
    let picture = DynamicImage::from(RgbaImage::from_raw(width, height, pixels)?).into_rgb8();
    let mut file = Vec::new();
    picture.write_to(&mut Cursor::new(&mut file), ImageFormat::Bmp).ok()?;
    Some(file.split_off(HEADER))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pictures::{prepare, Source};

    #[test]
    fn a_copied_picture_can_be_read() {
        let red = [200, 10, 20, 255].repeat(6);
        let picture = prepare(Source::Bitmap(bitmap(3, 2, red).unwrap())).ok().unwrap();
        let read = image::load_from_memory(&picture.bytes).unwrap().into_rgb8();
        assert_eq!((read.dimensions(), read.get_pixel(2, 1).0), ((3, 2), [200, 10, 20]));
        assert!(bitmap(3, 2, vec![0; 5]).is_none());
    }
}
