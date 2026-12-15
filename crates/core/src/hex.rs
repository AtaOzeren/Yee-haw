const DIGITS: &[u8; 16] = b"0123456789abcdef";

pub(crate) fn encode(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(char::from(DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    text
}

/// Returns `None` unless the whole text is pairs of hex digits. Only the macOS Keychain hands
/// values back in hex, so other systems build it for the tests alone.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn decode(text: &str) -> Option<Vec<u8>> {
    if text.is_empty() || !text.len().is_multiple_of(2) {
        return None;
    }
    text.as_bytes()
        .chunks(2)
        .map(|pair| {
            let high = char::from(pair[0]).to_digit(16)?;
            let low = char::from(pair[1]).to_digit(16)?;
            u8::try_from(high * 16 + low).ok()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_including_non_ascii() {
        let text = "spike – ünicode ok";
        assert_eq!(decode(&encode(text.as_bytes())).unwrap(), text.as_bytes());
    }

    #[test]
    fn encode_is_lowercase() {
        assert_eq!(encode(&[0x7b, 0xff]), "7bff");
    }

    #[test]
    fn decode_accepts_uppercase() {
        assert_eq!(decode("7BFF").unwrap(), [0x7b, 0xff]);
    }

    #[test]
    fn decode_rejects_non_hex() {
        for text in ["", "7", "7g", "{\"a\":1}"] {
            assert!(decode(text).is_none(), "{text}");
        }
    }
}
