//! Big5 (index Big5).

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::handler::{DecodeHandler, Decoded, EncodeHandler, Encoded, Pushback};
use crate::index;
use crate::tables::big5::BIG5;

/// Pointers below this are excluded when encoding ("index Big5 pointer").
const MIN_ENCODE_POINTER: usize = (0xA1 - 0x81) * 157;

/// Code points that take the *last* pointer rather than the first.
fn wants_last(c: char) -> bool {
    matches!(
        c,
        '\u{2550}' | '\u{255E}' | '\u{2561}' | '\u{256A}' | '\u{5341}' | '\u{5345}'
    )
}

/// "index Big5 pointer": first/last pointer maps over pointers at or above
/// [`MIN_ENCODE_POINTER`], built on first use.
fn encode_maps() -> &'static (HashMap<u16, usize>, HashMap<u16, usize>) {
    static MAPS: OnceLock<(HashMap<u16, usize>, HashMap<u16, usize>)> = OnceLock::new();
    MAPS.get_or_init(|| {
        let mut first = HashMap::new();
        let mut last = HashMap::new();
        for (pointer, &cp) in BIG5.iter().enumerate().skip(MIN_ENCODE_POINTER) {
            if cp != 0 {
                first.entry(cp).or_insert(pointer);
                last.insert(cp, pointer);
            }
        }
        (first, last)
    })
}

fn index_pointer(c: char) -> Option<usize> {
    let cp = u16::try_from(c as u32).ok()?;
    let (first, last) = encode_maps();
    if wants_last(c) {
        last.get(&cp).copied()
    } else {
        first.get(&cp).copied()
    }
}

/// The Big5 decoder.
#[derive(Debug)]
pub(crate) struct Big5Decoder {
    lead: u8,
}

impl Big5Decoder {
    pub(crate) fn new() -> Self {
        Self { lead: 0 }
    }
}

impl DecodeHandler for Big5Decoder {
    fn handle(&mut self, byte: Option<u8>, pushback: &mut Pushback) -> Decoded {
        let Some(byte) = byte else {
            if self.lead != 0 {
                self.lead = 0;
                return Decoded::Error;
            }
            return Decoded::Finished;
        };
        if self.lead != 0 {
            let lead = usize::from(self.lead);
            self.lead = 0;
            let offset = if byte < 0x7F { 0x40 } else { 0x62 };
            if matches!(byte, 0x40..=0x7E | 0xA1..=0xFE) {
                let pointer = (lead - 0x81) * 157 + (usize::from(byte) - offset);
                match pointer {
                    1133 => return Decoded::Two('\u{00CA}', '\u{0304}'),
                    1135 => return Decoded::Two('\u{00CA}', '\u{030C}'),
                    1164 => return Decoded::Two('\u{00EA}', '\u{0304}'),
                    1166 => return Decoded::Two('\u{00EA}', '\u{030C}'),
                    _ => {}
                }
                if let Some(c) = index::code_point(&BIG5, pointer) {
                    return Decoded::One(c);
                }
            }
            if byte.is_ascii() {
                pushback.prepend(&[byte]);
            }
            return Decoded::Error;
        }
        match byte {
            0x00..=0x7F => Decoded::One(char::from(byte)),
            0x81..=0xFE => {
                self.lead = byte;
                Decoded::Continue
            }
            _ => Decoded::Error,
        }
    }
}

/// The Big5 encoder.
#[derive(Debug)]
pub(crate) struct Big5Encoder;

impl Big5Encoder {
    pub(crate) fn new() -> Self {
        Self
    }
}

impl EncodeHandler for Big5Encoder {
    fn handle(&mut self, c: Option<char>, out: &mut Vec<u8>) -> Encoded {
        let Some(c) = c else {
            return Encoded::Finished;
        };
        if c.is_ascii() {
            out.push(c as u8);
            return Encoded::Continue;
        }
        let Some(pointer) = index_pointer(c) else {
            return Encoded::Error(c);
        };
        let lead = pointer / 157 + 0x81;
        let trail = pointer % 157;
        let offset = if trail < 0x3F { 0x40 } else { 0x62 };
        out.push(lead as u8);
        out.push((trail + offset) as u8);
        Encoded::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BIG5 as BIG5_ENC;
    use crate::handler::{OnError, OnUnmappable, decode_run, encode_run};

    fn decode(bytes: &[u8]) -> (String, bool) {
        let mut d = Big5Decoder::new();
        let mut pb = Pushback::default();
        let mut s = String::new();
        let run = decode_run(&mut d, &mut pb, bytes, true, &mut s, OnError::Replace);
        assert!(run.finished);
        (s, run.had_errors)
    }

    fn encode(text: &str) -> Result<Vec<u8>, char> {
        let mut e = Big5Encoder::new();
        let mut v = Vec::new();
        let run = encode_run(&mut e, text, true, &mut v, OnUnmappable::Stop);
        match run.unmappable {
            Some(c) => Err(c),
            None => Ok(v),
        }
    }

    fn two_byte(pointer: usize) -> [u8; 2] {
        let t = pointer % 157;
        [
            (pointer / 157 + 0x81) as u8,
            (t + if t < 0x3F { 0x40 } else { 0x62 }) as u8,
        ]
    }

    #[test]
    fn known_text() {
        assert_eq!(
            decode(&[0xA4, 0xA4, 0xA4, 0xE5]),
            ("中文".to_string(), false)
        );
        assert_eq!(encode("中文").unwrap(), [0xA4, 0xA4, 0xA4, 0xE5]);
        let bytes = encode("繁體").unwrap();
        assert_eq!(bytes.len(), 4);
        assert_eq!(decode(&bytes), ("繁體".to_string(), false));
        assert_eq!(decode(b"a\xA4\xA4b"), ("a中b".to_string(), false));
    }

    #[test]
    fn traditional_known_bytes() {
        // Derive the expected bytes from the table rather than hard-coding them.
        let pointer = BIG5.iter().position(|&v| v == 0x7E41).unwrap();
        assert_eq!(encode("繁").unwrap(), two_byte(pointer));
    }

    #[test]
    fn two_code_point_pointers() {
        assert_eq!(decode(&[0x88, 0x62]), ("\u{CA}\u{304}".to_string(), false));
        assert_eq!(decode(&[0x88, 0x64]), ("\u{CA}\u{30C}".to_string(), false));
        assert_eq!(decode(&[0x88, 0xA3]), ("\u{EA}\u{304}".to_string(), false));
        assert_eq!(decode(&[0x88, 0xA5]), ("\u{EA}\u{30C}".to_string(), false));
    }

    #[test]
    fn error_paths() {
        let bad = |s: &str| (s.to_string(), true);
        assert_eq!(decode(&[0x80]), bad("\u{FFFD}"));
        assert_eq!(decode(&[0xFF]), bad("\u{FFFD}"));
        // An ASCII trail is re-read; a non-ASCII one is swallowed.
        assert_eq!(decode(&[0xA4, 0x20]), bad("\u{FFFD} "));
        assert_eq!(decode(&[0xA4, 0x7F]), bad("\u{FFFD}\u{7F}"));
        assert_eq!(decode(&[0xA4, 0xA0]), bad("\u{FFFD}"));
        assert_eq!(decode(&[0xA4, 0xFF]), bad("\u{FFFD}"));
        // A re-read byte may itself be a lead.
        assert_eq!(decode(&[0x81, 0x41, 0x42]), bad("\u{FFFD}AB"));
        // A valid-range trail with no mapping (pointer 0 region).
        assert_eq!(decode(&[0x81, 0x40]), bad("\u{FFFD}@"));
        // Truncated at end-of-queue.
        assert_eq!(decode(&[0xA4]), bad("\u{FFFD}"));
        assert_eq!(decode(&[0x61, 0xA4]), bad("a\u{FFFD}"));
    }

    #[test]
    fn unencodable() {
        assert_eq!(encode("\u{1F600}"), Err('\u{1F600}'));
        assert_eq!(encode("\u{0E01}"), Err('\u{0E01}'));
    }

    #[test]
    fn last_pointer_code_points() {
        for c in [
            '\u{2550}', '\u{255E}', '\u{2561}', '\u{256A}', '\u{5341}', '\u{5345}',
        ] {
            let last = BIG5.iter().rposition(|&v| u32::from(v) == c as u32);
            if let Some(p) = last {
                assert_eq!(
                    encode(&c.to_string()).unwrap(),
                    two_byte(p),
                    "U+{:04X}",
                    c as u32
                );
            }
        }
    }

    #[test]
    fn round_trip_every_pointer() {
        let mut count = 0;
        for (pointer, &cp) in BIG5.iter().enumerate() {
            if cp == 0 {
                continue;
            }
            count += 1;
            let c = char::from_u32(u32::from(cp)).unwrap();
            let bytes = two_byte(pointer);
            let (s, errs) = decode(&bytes);
            // Pointer 5024 and above, plus any below it, decode straight.
            assert!(!errs, "pointer {pointer}");
            assert_eq!(s, c.to_string(), "pointer {pointer}");
            let expected = if pointer < MIN_ENCODE_POINTER {
                None
            } else if wants_last(c) {
                BIG5.iter().rposition(|&v| v == cp)
            } else {
                BIG5.iter()
                    .skip(MIN_ENCODE_POINTER)
                    .position(|&v| v == cp)
                    .map(|p| p + MIN_ENCODE_POINTER)
            };
            match expected {
                Some(p) => {
                    let enc = encode(&c.to_string()).unwrap();
                    assert_eq!(enc, two_byte(p), "U+{cp:04X}");
                    assert_eq!(decode(&enc).0, c.to_string());
                }
                None => {
                    // Reachable only below the exclusion point; may still be
                    // encodable through a later duplicate, which is fine.
                    let _ = encode(&c.to_string());
                }
            }
        }
        assert!(count > 10000);
    }

    fn decode_split(bytes: &[u8], at: usize) -> (String, bool) {
        let mut d = BIG5_ENC.new_decoder_without_bom_handling();
        let mut s = String::new();
        let (_, _, e1) = d.decode_to_string(&bytes[..at], &mut s, false);
        let (_, _, e2) = d.decode_to_string(&bytes[at..], &mut s, true);
        (s, e1 || e2)
    }

    #[test]
    fn streaming_split_everywhere() {
        let inputs: [&[u8]; 4] = [
            &[0x61, 0xA4, 0xA4, 0xA4, 0xE5, 0x88, 0x62, 0x88, 0xA5],
            &[0xA4, 0x20, 0x81, 0x41, 0xFF, 0x80],
            &[0x88, 0x62, 0xA4],
            &[0xA4, 0xA4, 0x88],
        ];
        for input in inputs {
            let whole = decode_split(input, input.len());
            for at in 0..=input.len() {
                assert_eq!(
                    decode_split(input, at),
                    whole,
                    "split at {at} of {input:02X?}"
                );
            }
        }
    }
}
