use crate::trivia::is_white_space_character;
use crate::util::ByteBuf;
use alloc::vec::Vec;

pub(crate) fn decode(data: &[u8], max_len: usize) -> Option<Vec<u8>> {
    decode_into(data, max_len)
}

pub(crate) fn decode_into<B: ByteBuf>(data: &[u8], max_len: usize) -> Option<B> {
    let mut has_whitespace = false;
    let mut end = data.len();

    for (idx, byte) in data.iter().enumerate() {
        has_whitespace |= is_white_space_character(*byte);

        if *byte == b'>' {
            end = idx;
            break;
        }
    }

    let data = &data[..end];
    let mut decoded = B::with_capacity(data.len().div_ceil(2).min(max_len));

    if !has_whitespace {
        if data.len().div_ceil(2) > max_len {
            return None;
        }

        let (chunks, remainder) = data.as_chunks::<2>();

        for &[hi, lo] in chunks {
            decoded.push(decode_hex_digit(hi)? << 4 | decode_hex_digit(lo)?);
        }

        if let [hi] = remainder {
            decoded.push(decode_hex_digit(*hi)? << 4);
        }
    } else {
        let mut iter = data.iter().copied();
        let mut read_byte = || -> Option<u8> {
            loop {
                let b = iter.next()?;
                if !is_white_space_character(b) {
                    return Some(b);
                }
            }
        };

        let mut len = 0;

        loop {
            let pair = (read_byte(), read_byte());

            if pair.0.is_some() {
                len += 1;

                if len > max_len {
                    return None;
                }
            }

            match pair {
                (Some(hi), Some(lo)) => {
                    decoded.push(decode_hex_digit(hi)? << 4 | decode_hex_digit(lo)?);
                }
                (Some(hi), None) => {
                    decoded.push(decode_hex_digit(hi)? << 4);

                    break;
                }
                (None, _) => break,
            }
        }
    }

    Some(decoded)
}

#[inline(always)]
pub(crate) fn decode_hex_digit(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'A'..=b'F' => Some(c - b'A' + 10),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use crate::filter::ascii_hex::decode;

    #[test]
    fn decode_simple() {
        let input = b"AF3E2901>";
        assert_eq!(
            decode(input, usize::MAX).unwrap(),
            vec![0xaf, 0x3e, 0x29, 0x01]
        );
    }

    #[test]
    fn decode_whitespaces() {
        let input = b"AF3   E2   901>";
        assert_eq!(
            decode(input, usize::MAX).unwrap(),
            vec![0xaf, 0x3e, 0x29, 0x01]
        );
    }

    #[test]
    fn decode_without_gt() {
        let input = b"AF3E2901";
        assert_eq!(
            decode(input, usize::MAX).unwrap(),
            vec![0xaf, 0x3e, 0x29, 0x01]
        );
    }

    #[test]
    fn decode_with_padding() {
        let input = b"AF3E291>";
        assert_eq!(
            decode(input, usize::MAX).unwrap(),
            vec![0xaf, 0x3e, 0x29, 0x10]
        );
    }

    #[test]
    fn decode_too_long() {
        assert!(decode(b"414243>", 2).is_none());
        assert!(decode(b"41 42 43>", 2).is_none());
        assert_eq!(decode(b"41 42 43>", 3).unwrap(), b"ABC");
    }
}
