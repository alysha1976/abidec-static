//! Decoding of statically sized ABI words into canonical text.

use std::fmt;

use crate::types::TypeSpec;

/// Width of a single ABI word in bytes.
pub const WORD: usize = 32;

/// Errors raised while turning hex payloads into words or values.
#[derive(Debug, PartialEq, Eq)]
pub enum DecodeError {
    OddHex,
    InvalidHex(char),
    UnalignedData { len: usize },
    WordCount { expected: usize, actual: usize },
    NonCanonical(&'static str),
    InvalidBool(u8),
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::OddHex => write!(f, "hex payload has an odd number of digits"),
            DecodeError::InvalidHex(c) => write!(f, "invalid hex digit {c:?}"),
            DecodeError::UnalignedData { len } => {
                write!(f, "payload is {len} bytes, not a multiple of {WORD}")
            }
            DecodeError::WordCount { expected, actual } => {
                write!(f, "expected {expected} words, decoded {actual}")
            }
            DecodeError::NonCanonical(what) => write!(f, "{what} is not canonically encoded"),
            DecodeError::InvalidBool(byte) => write!(f, "bool word ends with {byte:#04x}"),
        }
    }
}

impl std::error::Error for DecodeError {}

/// Parse a hex payload into 32-byte words.
pub fn parse_words(input: &str) -> Result<Vec<[u8; WORD]>, DecodeError> {
    let trimmed = input.trim();
    let body = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);
    if body.len() % 2 != 0 {
        return Err(DecodeError::OddHex);
    }
    let chars: Vec<char> = body.chars().collect();
    let mut bytes = Vec::with_capacity(chars.len() / 2);
    for pair in chars.chunks(2) {
        bytes.push(nibble(pair[0])? << 4 | nibble(pair[1])?);
    }
    if bytes.len() % WORD != 0 {
        return Err(DecodeError::UnalignedData { len: bytes.len() });
    }
    let mut words = Vec::with_capacity(bytes.len() / WORD);
    for chunk in bytes.chunks(WORD) {
        let mut word = [0u8; WORD];
        word.copy_from_slice(chunk);
        words.push(word);
    }
    Ok(words)
}

fn nibble(c: char) -> Result<u8, DecodeError> {
    c.to_digit(16)
        .map(|digit| digit as u8)
        .ok_or(DecodeError::InvalidHex(c))
}

/// Decode one word per type and render each as `<type> <value>`.
pub fn decode_words(specs: &[TypeSpec], words: &[[u8; WORD]]) -> Result<Vec<String>, DecodeError> {
    if specs.len() != words.len() {
        return Err(DecodeError::WordCount {
            expected: specs.len(),
            actual: words.len(),
        });
    }
    specs
        .iter()
        .zip(words)
        .map(|(spec, word)| {
            decode_word(*spec, word).map(|value| format!("{} {value}", spec.name()))
        })
        .collect()
}

/// Decode a single word into its canonical text form.
pub fn decode_word(spec: TypeSpec, word: &[u8; WORD]) -> Result<String, DecodeError> {
    match spec {
        TypeSpec::Uint(bits) => {
            check_zero_padding(word, bits)?;
            Ok(to_decimal(word))
        }
        TypeSpec::Int(bits) => {
            check_sign_padding(word, bits)?;
            let negative = word[0] & 0x80 != 0;
            let magnitude = if negative { twos_complement(word) } else { *word };
            let text = to_decimal(&magnitude);
            Ok(if negative { format!("-{text}") } else { text })
        }
        TypeSpec::Address => {
            if word[..12].iter().any(|byte| *byte != 0) {
                return Err(DecodeError::NonCanonical("address"));
            }
            Ok(format!("0x{}", hex(&word[12..])))
        }
        TypeSpec::Bool => {
            if word[..31].iter().any(|byte| *byte != 0) || word[31] > 1 {
                return Err(DecodeError::InvalidBool(word[31]));
            }
            Ok(if word[31] == 1 { "true" } else { "false" }.to_string())
        }
        TypeSpec::Bytes32 => Ok(format!("0x{}", hex(word))),
    }
}

fn check_zero_padding(word: &[u8; WORD], bits: usize) -> Result<(), DecodeError> {
    let pad = WORD - bits / 8;
    if word[..pad].iter().any(|byte| *byte != 0) {
        return Err(DecodeError::NonCanonical("uint"));
    }
    Ok(())
}

fn check_sign_padding(word: &[u8; WORD], bits: usize) -> Result<(), DecodeError> {
    let pad = WORD - bits / 8;
    if pad == 0 {
        return Ok(());
    }
    let fill = if word[pad] & 0x80 != 0 { 0xff } else { 0x00 };
    if word[..pad].iter().any(|byte| *byte != fill) {
        return Err(DecodeError::NonCanonical("int"));
    }
    Ok(())
}

fn twos_complement(word: &[u8; WORD]) -> [u8; WORD] {
    let mut out = [0u8; WORD];
    let mut carry: u16 = 1;
    for index in (0..WORD).rev() {
        let sum = (!word[index]) as u16 + carry;
        out[index] = sum as u8;
        carry = sum >> 8;
    }
    out
}

/// Render a 256-bit big-endian word as an unsigned decimal string.
pub fn to_decimal(word: &[u8; WORD]) -> String {
    if word.iter().all(|byte| *byte == 0) {
        return "0".to_string();
    }
    let mut digits: Vec<u8> = Vec::new();
    let mut buffer = *word;
    while buffer.iter().any(|byte| *byte != 0) {
        let mut remainder: u32 = 0;
        for byte in buffer.iter_mut() {
            let acc = remainder * 256 + *byte as u32;
            *byte = (acc / 10) as u8;
            remainder = acc % 10;
        }
        digits.push(b'0' + remainder as u8);
    }
    digits.reverse();
    String::from_utf8(digits).expect("decimal digits are ascii")
}

/// Lowercase hex encoding without a prefix.
pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word_tail(tail: &[u8]) -> [u8; WORD] {
        let mut word = [0u8; WORD];
        word[WORD - tail.len()..].copy_from_slice(tail);
        word
    }

    #[test]
    fn parses_prefixed_and_bare_hex() {
        let body = "11".repeat(WORD);
        assert_eq!(parse_words(&body).unwrap().len(), 1);
        assert_eq!(parse_words(&format!("0x{body}")).unwrap().len(), 1);
    }

    #[test]
    fn rejects_odd_and_unaligned_hex() {
        assert_eq!(parse_words("0xabc"), Err(DecodeError::OddHex));
        assert_eq!(parse_words("0xabcd"), Err(DecodeError::UnalignedData { len: 2 }));
    }

    #[test]
    fn rejects_unknown_hex_digits() {
        let payload = format!("0x{}", "zz".repeat(WORD));
        assert_eq!(parse_words(&payload), Err(DecodeError::InvalidHex('z')));
    }

    #[test]
    fn decodes_uint_and_rejects_dirty_padding() {
        let word = word_tail(&[0x1f]);
        assert_eq!(decode_word(TypeSpec::Uint(256), &word).unwrap(), "31");
        let dirty = word_tail(&[0x01, 0x00]);
        assert_eq!(decode_word(TypeSpec::Uint(8), &dirty), Err(DecodeError::NonCanonical("uint")));
    }

    #[test]
    fn decodes_negative_ints() {
        let minus_one = [0xffu8; WORD];
        assert_eq!(decode_word(TypeSpec::Int(256), &minus_one).unwrap(), "-1");
        let mut word = [0xffu8; WORD];
        word[31] = 0xfe;
        assert_eq!(decode_word(TypeSpec::Int(8), &word).unwrap(), "-2");
    }

    #[test]
    fn decodes_addresses_and_bools() {
        let address = word_tail(&[0x11; 20]);
        let expected = format!("0x{}", "11".repeat(20));
        assert_eq!(decode_word(TypeSpec::Address, &address).unwrap(), expected);
        assert_eq!(decode_word(TypeSpec::Bool, &word_tail(&[1])).unwrap(), "true");
        assert_eq!(decode_word(TypeSpec::Bool, &word_tail(&[2])), Err(DecodeError::InvalidBool(2)));
    }

    #[test]
    fn converts_words_to_decimal() {
        assert_eq!(to_decimal(&[0u8; WORD]), "0");
        assert_eq!(to_decimal(&word_tail(&[0x01, 0x00])), "256");
        assert_eq!(to_decimal(&word_tail(&[0xff])), "255");
    }

    #[test]
    fn reports_word_count_mismatch() {
        let words = parse_words(&"00".repeat(WORD)).unwrap();
        let result = decode_words(&[TypeSpec::Uint(256), TypeSpec::Bool], &words);
        assert_eq!(result, Err(DecodeError::WordCount { expected: 2, actual: 1 }));
    }
}
