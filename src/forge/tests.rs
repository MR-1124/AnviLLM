use image::RgbaImage;

use super::*;

const WIDTH: u32 = 144;
const HEIGHT: u32 = 66;
/// The color of a "z" when it is brightest.
const PALE: [u8; 4] = [0xa9, 0xbf, 0xe0, 255];
/// Where they rise, from the head of the cat to below the lamp: left, top, width, height.
const ABOVE_CAT: [u32; 4] = [44, 20, 18, 27];
/// The sleeping cat.
const CAT: [u32; 4] = [34, 53, 12, 8];

fn sheet(hour: u32) -> RgbaImage {
    image::load_from_memory(TIMES[time_at(hour)].picture).unwrap().into_rgba8()
}

fn part(sheet: &RgbaImage, frame: u32, [left, top, width, height]: [u32; 4]) -> RgbaImage {
    let (x, y) = (frame % 4 * WIDTH + left, frame / 4 * HEIGHT + top);
    image::imageops::crop_imm(sheet, x, y, width, height).to_image()
}

#[test]
fn every_hour_has_its_picture() {
    let times: Vec<usize> = [0, 5, 6, 9, 10, 16, 17, 21, 22, 23].map(time_at).into();
    assert_eq!(times, [3, 3, 0, 0, 1, 1, 2, 2, 3, 3]);
    for time in TIMES {
        let picture = image::load_from_memory(time.picture).unwrap();
        assert_eq!((picture.width(), picture.height()), (4 * WIDTH, 2 * HEIGHT));
    }
}

#[test]
fn a_z_is_above_the_cat_only_at_night() {
    for (hour, asleep) in [(22, true), (0, true), (5, true), (6, false), (10, false), (17, false), (21, false)] {
        let sheet = sheet(hour);
        for frame in 0..FRAMES as u32 {
            let z = part(&sheet, frame, ABOVE_CAT).pixels().any(|pixel| pixel.0 == PALE);
            assert_eq!(z, asleep, "at {hour}, picture {frame}");
        }
    }
}

/// Only the z move. A cat that breathes was tried and not liked.
#[test]
fn the_cat_lies_still_at_night() {
    let night = sheet(23);
    let first = part(&night, 0, CAT);
    assert!((1..FRAMES as u32).all(|frame| part(&night, frame, CAT) == first));
}
