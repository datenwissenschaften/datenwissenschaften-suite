//! Turning a byte stream (a terminal's output) into text without splitting a UTF-8 character
//! across two chunks.

/// Takes the complete part of `buf` as text. A character cut off at the end stays in `buf`
/// for the next chunk; invalid bytes become U+FFFD.
pub fn take_complete(buf: &mut Vec<u8>) -> String {
    let mut cut = buf.len();
    // Walk back over continuation bytes (at most 3) to the lead byte of the last character.
    for back in 1..=buf.len().min(4) {
        let b = buf[buf.len() - back];
        if b & 0xC0 == 0x80 {
            continue;
        }
        let need = match b {
            0xF0.. => 4,
            0xE0.. => 3,
            0xC0.. => 2,
            _ => 1,
        };
        if need > back {
            cut = buf.len() - back;
        }
        break;
    }
    let text = String::from_utf8_lossy(&buf[..cut]).into_owned();
    buf.drain(..cut);
    text
}

#[cfg(test)]
mod tests {
    use super::take_complete;

    #[test]
    fn keeps_a_split_character_for_the_next_chunk() {
        let mut buf = b"Gr\xC3".to_vec();
        assert_eq!(take_complete(&mut buf), "Gr");
        assert_eq!(buf, b"\xC3");
        buf.extend_from_slice(b"\xBC\xC3\x9F \xE2\x82");
        assert_eq!(take_complete(&mut buf), "\u{fc}\u{df} ");
        buf.push(0xAC);
        assert_eq!(take_complete(&mut buf), "\u{20ac}");
        assert!(buf.is_empty());
    }

    #[test]
    fn replaces_invalid_bytes() {
        let mut buf = b"a\xFFb".to_vec();
        assert_eq!(take_complete(&mut buf), "a\u{fffd}b");
        assert!(buf.is_empty());
    }
}
