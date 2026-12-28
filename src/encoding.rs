//! Text files of other programs. PowerShell writes UTF-16, and older Windows programs one byte for
//! each letter.

/// What Windows-1252 has where Latin-1 has nothing to see.
const WINDOWS: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž', '\u{8F}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}', 'ž', 'Ÿ',
];

/// `None` when it is no text.
pub fn decode(bytes: Vec<u8>) -> Option<String> {
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return wide(rest, u16::from_le_bytes);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return wide(rest, u16::from_be_bytes);
    }
    match String::from_utf8(bytes) {
        Ok(text) => Some(text).filter(|text| !text.contains('\0')),
        Err(error) => single(error.as_bytes()),
    }
}

fn wide(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> Option<String> {
    let pairs = bytes.chunks_exact(2);
    // Half a letter at the end.
    if !pairs.remainder().is_empty() {
        return None;
    }
    let units: Vec<u16> = pairs.map(|pair| unit([pair[0], pair[1]])).collect();
    let text = String::from_utf16(&units).ok()?;
    (!text.contains('\0')).then_some(text)
}

/// Pictures and programs have bytes that no text has.
fn single(bytes: &[u8]) -> Option<String> {
    let in_text = |byte: &u8| *byte >= 0x20 && *byte != 0x7F || b"\t\n\r\x0C\x1B".contains(byte);
    bytes.iter().all(in_text).then(|| bytes.iter().map(|&byte| windows_letter(byte)).collect())
}

pub fn windows_letter(byte: u8) -> char {
    match byte {
        0x80..=0x9F => WINDOWS[usize::from(byte - 0x80)],
        _ => char::from(byte),
    }
}

#[cfg(test)]
mod tests {
    use super::decode;

    #[test]
    fn reads_what_windows_programs_write() {
        let wide = |mark: [u8; 2], unit: fn(u16) -> [u8; 2]| {
            let letters = "Hej å 👍\r\n".encode_utf16().flat_map(unit);
            mark.into_iter().chain(letters).collect::<Vec<u8>>()
        };
        for bytes in [wide([0xFF, 0xFE], u16::to_le_bytes), wide([0xFE, 0xFF], u16::to_be_bytes)] {
            assert_eq!(decode(bytes).as_deref(), Some("Hej å 👍\r\n"));
        }
        assert_eq!(decode("Hej å".into()).as_deref(), Some("Hej å"));
        assert_eq!(decode(b"r\xE4ksm\xF6rg\xE5s 5 \x80".to_vec()).as_deref(), Some("räksmörgås 5 €"));
    }

    #[test]
    fn refuses_what_is_no_text() {
        for bytes in [&[0, 1, 2][..], b"\x89PNG\r\n\x1A\n", &[0xFF, 0xD8, 0xFF, 0xE0, 0, 16], &[0xFF, 0xFE, 65]] {
            assert_eq!(decode(bytes.to_vec()), None);
        }
    }
}
