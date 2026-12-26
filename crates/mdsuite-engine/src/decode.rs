/// Decode a text file. Honors UTF-8 and UTF-16 byte order marks, then tries
/// UTF-8, and finally reads each byte as Latin-1 so older files still open.
pub fn decode(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(rest, u16::from_le_bytes);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(rest, u16::from_be_bytes);
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
    }
}

fn utf16(bytes: &[u8], read: fn([u8; 2]) -> u16) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| read(*pair))
        .collect();
    String::from_utf16_lossy(&units)
}

#[cfg(test)]
mod tests {
    use super::decode;

    #[test]
    fn decodes_common_encodings() {
        assert_eq!(decode("ação".as_bytes()), "ação");
        assert_eq!(decode(b"\xEF\xBB\xBF# T"), "# T");
        assert_eq!(decode(b"\xFF\xFEa\0\xE7\0"), "aç");
        assert_eq!(decode(b"\xFE\xFF\0a\0\xE7"), "aç");
        assert_eq!(decode(b"a\xE7\xE3o"), "ação");
    }
}
