//! Checks a picture, makes the small one for the window and the file for the model.

use std::io::Cursor;
use std::path::PathBuf;

use image::codecs::bmp::BmpDecoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

/// The small picture fits in this many pixels, enough for a sharp one on a screen at 150 %.
const SMALL: (u32, u32) = (360, 240);
const MOST_BYTES: u64 = 40 * 1024 * 1024;
const MOST_PIXELS_ACROSS: u32 = 16_000;

pub enum Source {
    File(PathBuf),
    /// A picture that the program itself has made.
    Bytes(Vec<u8>),
    /// From the Windows clipboard: a bitmap without its file header.
    Bitmap(Vec<u8>),
}

pub struct Prepared {
    /// A PNG or JPEG file, the formats that every engine can read.
    pub bytes: Vec<u8>,
    pub ending: &'static str,
    small: SharedPixelBuffer<Rgba8Pixel>,
}

impl Prepared {
    pub fn image(&self) -> Image {
        Image::from_rgba8(self.small.clone())
    }

    pub fn small_png(&self) -> std::io::Result<Vec<u8>> {
        let (width, height) = (self.small.width(), self.small.height());
        let pixels = self.small.as_bytes().to_vec();
        let image = image::RgbaImage::from_raw(width, height, pixels)
            .ok_or_else(|| std::io::Error::other("the small picture has no pixels"))?;
        encode(&image.into(), ImageFormat::Png).map_err(std::io::Error::other)
    }
}

pub fn prepare(source: Source) -> Result<Prepared, String> {
    match source {
        Source::File(file) => {
            let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
            read_file(file).map_err(|reason| format!("{name} was not added: {reason}"))
        }
        Source::Bytes(bytes) => from_bytes(bytes).map_err(|error| error.to_string()),
        Source::Bitmap(bytes) => {
            let decoder = BmpDecoder::new_without_file_header(Cursor::new(bytes));
            let picture = decoder.and_then(DynamicImage::from_decoder);
            picture
                .and_then(|picture| finish(&picture, None))
                .map_err(|error| format!("The copied picture was not added: {error}"))
        }
    }
}

fn read_file(file: PathBuf) -> Result<Prepared, String> {
    let size = std::fs::metadata(&file).map_err(|error| error.to_string())?.len();
    if size > MOST_BYTES {
        return Err(format!("it is larger than {} MB", MOST_BYTES / 1024 / 1024));
    }
    let bytes = std::fs::read(&file).map_err(|error| error.to_string())?;
    from_bytes(bytes).map_err(|error| match error {
        image::ImageError::Unsupported(_) => "it is not a PNG, JPEG, WebP or BMP picture".to_owned(),
        error => error.to_string(),
    })
}

/// The content decides about the format, not the ending of the name.
fn reader(bytes: &[u8]) -> image::ImageResult<ImageReader<Cursor<&[u8]>>> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MOST_PIXELS_ACROSS);
    limits.max_image_height = Some(MOST_PIXELS_ACROSS);
    reader.limits(limits);
    Ok(reader)
}

/// A picture made smaller until it fits, but never larger.
pub fn fitting(bytes: &[u8], room: (u32, u32)) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let picture = reader(bytes).ok()?.decode().ok()?;
    let picture = match picture.width() > room.0 || picture.height() > room.1 {
        true => picture.resize(room.0, room.1, FilterType::Triangle).into_rgba8(),
        false => picture.into_rgba8(),
    };
    Some(SharedPixelBuffer::clone_from_slice(&picture, picture.width(), picture.height()))
}

fn from_bytes(bytes: Vec<u8>) -> image::ImageResult<Prepared> {
    let reader = reader(&bytes)?;
    let format = reader.format();
    let mut decoder = reader.into_decoder()?;
    let turned = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut picture = DynamicImage::from_decoder(decoder)?;
    if turned != Orientation::NoTransforms {
        // Phones save photos lying down with a note to turn them. Engines ignore that note.
        picture.apply_orientation(turned);
        return finish(&picture, None);
    }
    let same = format.filter(|format| matches!(format, ImageFormat::Png | ImageFormat::Jpeg));
    finish(&picture, same.map(|format| (format, bytes)))
}

/// Keep the file as it was when the engine can read it, else write a new one.
fn finish(
    picture: &DynamicImage,
    kept: Option<(ImageFormat, Vec<u8>)>,
) -> image::ImageResult<Prepared> {
    let (format, bytes) = match kept {
        Some(kept) => kept,
        None => (ImageFormat::Png, encode(picture, ImageFormat::Png)?),
    };
    let small = match picture.width() > SMALL.0 || picture.height() > SMALL.1 {
        true => picture.thumbnail(SMALL.0, SMALL.1).to_rgba8(),
        false => picture.to_rgba8(),
    };
    Ok(Prepared {
        bytes,
        ending: if format == ImageFormat::Jpeg { "jpg" } else { "png" },
        small: SharedPixelBuffer::clone_from_slice(&small, small.width(), small.height()),
    })
}

fn encode(picture: &DynamicImage, format: ImageFormat) -> image::ImageResult<Vec<u8>> {
    let mut bytes = Cursor::new(Vec::new());
    picture.write_to(&mut bytes, format)?;
    Ok(bytes.into_inner())
}

pub fn small_image(png: &[u8]) -> Option<Image> {
    let small = image::load_from_memory_with_format(png, ImageFormat::Png).ok()?.to_rgba8();
    let pixels = SharedPixelBuffer::clone_from_slice(&small, small.width(), small.height());
    Some(Image::from_rgba8(pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(format: ImageFormat) -> Vec<u8> {
        encode(&DynamicImage::new_rgb8(1000, 500), format).unwrap()
    }

    #[test]
    fn keeps_what_engines_read_and_converts_the_rest() {
        let png = picture(ImageFormat::Png);
        let kept = from_bytes(png.clone()).unwrap();
        assert_eq!((kept.ending, &kept.bytes), ("png", &png));
        assert_eq!((kept.small.width(), kept.small.height()), (360, 180));
        assert_eq!(from_bytes(picture(ImageFormat::Jpeg)).unwrap().ending, "jpg");
        assert_eq!(from_bytes(picture(ImageFormat::Bmp)).unwrap().ending, "png");
        assert!(small_image(&kept.small_png().unwrap()).is_some());
    }

    #[test]
    fn fits_a_large_picture_and_leaves_a_small_one() {
        let png = picture(ImageFormat::Png);
        let size = |room| fitting(&png, room).map(|picture| (picture.width(), picture.height()));
        assert_eq!(size((500, 500)), Some((500, 250)));
        assert_eq!(size((2000, 100)), Some((200, 100)));
        assert_eq!(size((4000, 4000)), Some((1000, 500)));
        assert!(fitting(b"not a picture", (10, 10)).is_none());
    }

    #[test]
    fn reads_the_clipboards_bitmap() {
        let file = picture(ImageFormat::Bmp);
        let copied = prepare(Source::Bitmap(file[14..].to_vec())).unwrap();
        assert_eq!(copied.ending, "png");
    }

    #[test]
    fn says_no_to_other_files() {
        assert!(from_bytes(b"not a picture".to_vec()).is_err());
        assert!(prepare(Source::File("missing.png".into())).is_err());
    }
}
