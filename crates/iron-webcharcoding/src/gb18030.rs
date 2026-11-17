//! gb18030 and GBK (index gb18030 and index gb18030 ranges).
//!
//! Both encodings share one decoder (the standard decodes GBK with the
//! gb18030 decoder). The encoders differ in two ways: GBK writes U+20AC as
//! 0x80 and never writes a four-byte sequence.

use std::sync::LazyLock;

use crate::handler::{DecodeHandler, Decoded, EncodeHandler, Encoded, Pushback};
use crate::index::{self, Reverse};
use crate::tables::gb18030::{GB18030, GB18030_RANGES};

/// The pointer of the first supplementary-plane code point, U+10000.
const SUPPLEMENTARY_POINTER: u32 = 189_000;
/// The last pointer the ranges index covers in the BMP (U+FFFF).
const LAST_BMP_POINTER: u32 = 39_419;
/// The last valid four-byte pointer (U+10FFFF).
const LAST_POINTER: u32 = 1_237_575;

static REVERSE: LazyLock<Reverse> = LazyLock::new(Reverse::new);

/// "index gb18030 ranges code point" for `pointer`.
fn ranges_code_point(pointer: u32) -> Option<char> {
    if (pointer > LAST_BMP_POINTER && pointer < SUPPLEMENTARY_POINTER) || pointer > LAST_POINTER {
        return None;
    }
    if pointer == 7457 {
        return Some('\u{E7C7}');
    }
    if pointer >= SUPPLEMENTARY_POINTER {
        // The standard's range table ends with (189000, U+10000); ours holds
        // only the BMP runs, so the supplementary formula is applied here.
        return char::from_u32(0x10000 + pointer - SUPPLEMENTARY_POINTER);
    }
    // The last entry whose pointer offset is <= `pointer`; the table starts at
    // pointer 0, so there always is one.
    let i = GB18030_RANGES
        .partition_point(|&(p, _)| p <= pointer)
        .checked_sub(1)?;
    let (pointer_offset, code_point_offset) = GB18030_RANGES[i];
    char::from_u32(code_point_offset + pointer - pointer_offset)
}

/// "index gb18030 ranges pointer" for `c`.
fn ranges_pointer(c: char) -> u32 {
    let cp = c as u32;
    if cp == 0xE7C7 {
        return 7457;
    }
    if cp >= 0x10000 {
        return SUPPLEMENTARY_POINTER + cp - 0x10000;
    }
    // The last entry whose code point offset is <= `cp`. Code points below
    // U+0080 never get here (they are ASCII); the first entry is U+0080.
    let i = GB18030_RANGES
        .partition_point(|&(_, c)| c <= cp)
        .saturating_sub(1);
    let (pointer_offset, code_point_offset) = GB18030_RANGES[i];
    pointer_offset + cp - code_point_offset
}

/// The gb18030 decoder (also GBK's).
#[derive(Debug)]
pub(crate) struct Gb18030Decoder {
    first: u8,
    second: u8,
    third: u8,
}

impl Gb18030Decoder {
    pub(crate) fn new() -> Self {
        Self {
            first: 0,
            second: 0,
            third: 0,
        }
    }

    fn reset(&mut self) {
        self.first = 0;
        self.second = 0;
        self.third = 0;
    }
}

impl DecodeHandler for Gb18030Decoder {
    fn handle(&mut self, byte: Option<u8>, pushback: &mut Pushback) -> Decoded {
        let Some(byte) = byte else {
            if self.first != 0 || self.second != 0 || self.third != 0 {
                self.reset();
                return Decoded::Error;
            }
            return Decoded::Finished;
        };
        if self.third != 0 {
            if !(0x30..=0x39).contains(&byte) {
                pushback.prepend(&[self.second, self.third, byte]);
                self.reset();
                return Decoded::Error;
            }
            let pointer = (u32::from(self.first) - 0x81) * (10 * 126 * 10)
                + (u32::from(self.second) - 0x30) * (10 * 126)
                + (u32::from(self.third) - 0x81) * 10
                + u32::from(byte)
                - 0x30;
            self.reset();
            return match ranges_code_point(pointer) {
                Some(c) => Decoded::One(c),
                None => Decoded::Error,
            };
        }
        if self.second != 0 {
            if (0x81..=0xFE).contains(&byte) {
                self.third = byte;
                return Decoded::Continue;
            }
            pushback.prepend(&[self.second, byte]);
            self.first = 0;
            self.second = 0;
            return Decoded::Error;
        }
        if self.first != 0 {
            if (0x30..=0x39).contains(&byte) {
                self.second = byte;
                return Decoded::Continue;
            }
            let lead = usize::from(self.first);
            self.first = 0;
            let offset = if byte < 0x7F { 0x40 } else { 0x41 };
            if matches!(byte, 0x40..=0x7E | 0x80..=0xFE) {
                let pointer = (lead - 0x81) * 190 + (usize::from(byte) - offset);
                if let Some(c) = index::code_point32(&GB18030, pointer) {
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
            0x80 => Decoded::One('\u{20AC}'),
            0x81..=0xFE => {
                self.first = byte;
                Decoded::Continue
            }
            _ => Decoded::Error,
        }
    }
}

/// The gb18030 encoder, or GBK's when `gbk` is set.
#[derive(Debug)]
pub(crate) struct Gb18030Encoder {
    gbk: bool,
}

impl Gb18030Encoder {
    pub(crate) fn new(gbk: bool) -> Self {
        Self { gbk }
    }
}

impl EncodeHandler for Gb18030Encoder {
    fn handle(&mut self, c: Option<char>, out: &mut Vec<u8>) -> Encoded {
        let Some(c) = c else {
            return Encoded::Finished;
        };
        if c.is_ascii() {
            out.push(c as u8);
            return Encoded::Continue;
        }
        if c == '\u{E5E5}' {
            return Encoded::Error(c);
        }
        if self.gbk && c == '\u{20AC}' {
            out.push(0x80);
            return Encoded::Continue;
        }
        if let Some(pointer) = REVERSE.first32(&GB18030, c) {
            let lead = pointer / 190 + 0x81;
            let trail = pointer % 190;
            let offset = if trail < 0x3F { 0x40 } else { 0x41 };
            out.push(lead as u8);
            out.push((trail + offset) as u8);
            return Encoded::Continue;
        }
        if self.gbk {
            return Encoded::Error(c);
        }
        let pointer = ranges_pointer(c);
        // The standard assumes every BMP code point without a two-byte form
        // lands in a range. With ICU's data a handful do not (the private-use
        // code points GB 18030-2005 displaced, and those ICU gave real
        // characters), and the arithmetic would then name a sequence that
        // decodes to something else. Refuse instead of writing it.
        if ranges_code_point(pointer) != Some(c) {
            return Encoded::Error(c);
        }
        let b1 = pointer / (10 * 126 * 10);
        let pointer = pointer % (10 * 126 * 10);
        let b2 = pointer / (10 * 126);
        let pointer = pointer % (10 * 126);
        let b3 = pointer / 10;
        let b4 = pointer % 10;
        out.extend_from_slice(&[
            (b1 + 0x81) as u8,
            (b2 + 0x30) as u8,
            (b3 + 0x81) as u8,
            (b4 + 0x30) as u8,
        ]);
        Encoded::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handler::{OnError, OnUnmappable, decode_run, encode_run};
    use crate::{Encoding, GB18030 as GB18030_ENC, GBK};

    fn decode(bytes: &[u8]) -> (String, bool) {
        let mut d = Gb18030Decoder::new();
        let mut pb = Pushback::default();
        let mut s = String::new();
        let run = decode_run(&mut d, &mut pb, bytes, true, &mut s, OnError::Replace);
        assert!(run.finished);
        (s, run.had_errors)
    }

    fn encode(text: &str, gbk: bool) -> Result<Vec<u8>, char> {
        let mut e = Gb18030Encoder::new(gbk);
        let mut v = Vec::new();
        let run = encode_run(&mut e, text, true, &mut v, OnUnmappable::Stop);
        match run.unmappable {
            Some(c) => Err(c),
            None => Ok(v),
        }
    }

    fn two_byte(pointer: usize) -> [u8; 2] {
        let t = (pointer % 190) as u8;
        [
            (pointer / 190 + 0x81) as u8,
            t + if t < 0x3F { 0x40 } else { 0x41 },
        ]
    }

    #[test]
    fn known_text() {
        assert_eq!(
            decode(&[0xD6, 0xD0, 0xCE, 0xC4]),
            ("中文".to_string(), false)
        );
        assert_eq!(encode("中文", true).unwrap(), [0xD6, 0xD0, 0xCE, 0xC4]);
        assert_eq!(encode("中文", false).unwrap(), [0xD6, 0xD0, 0xCE, 0xC4]);
        assert_eq!(decode(b"a\xD6\xD0b"), ("a中b".to_string(), false));
    }

    #[test]
    fn euro_sign() {
        assert_eq!(decode(&[0x80]), ("\u{20AC}".to_string(), false));
        assert_eq!(encode("\u{20AC}", true).unwrap(), [0x80]);
        // gb18030 proper writes it as a two-byte sequence.
        let g = encode("\u{20AC}", false).unwrap();
        assert_ne!(g, [0x80]);
        assert_eq!(decode(&g).0, "\u{20AC}");
    }

    #[test]
    fn four_byte_bmp() {
        // U+0080 is pointer 0.
        assert_eq!(
            decode(&[0x81, 0x30, 0x81, 0x30]),
            ("\u{80}".to_string(), false)
        );
        assert_eq!(encode("\u{80}", false).unwrap(), [0x81, 0x30, 0x81, 0x30]);
        assert_eq!(
            decode(&[0x81, 0x30, 0x84, 0x36]),
            ("\u{A5}".to_string(), false)
        );
        assert_eq!(encode("\u{A5}", false).unwrap(), [0x81, 0x30, 0x84, 0x36]);
        assert_eq!(
            decode(&[0x81, 0x39, 0xEE, 0x39]),
            ("\u{3400}".to_string(), false)
        );
        assert_eq!(encode("\u{3400}", false).unwrap(), [0x81, 0x39, 0xEE, 0x39]);
        // The pointer past it is an error.
        assert_eq!(
            decode(&[0x84, 0x31, 0xA5, 0x30]),
            ("\u{FFFD}".to_string(), true)
        );
        // Pointer 7457 is U+E7C7 by the standard's special case.
        assert_eq!(
            decode(&[0x81, 0x35, 0xF4, 0x37]),
            ("\u{E7C7}".to_string(), false)
        );
        assert_eq!(encode("\u{E7C7}", false).unwrap(), [0x81, 0x35, 0xF4, 0x37]);
    }

    #[test]
    fn supplementary() {
        // U+1F600: pointer 189000 + 0xF600 = 251976
        // = 0x13 * 12600 + 0x09 * 1260 + 0x7B * 10 + 6 -> 94 39 FC 36.
        assert_eq!(
            decode(&[0x94, 0x39, 0xFC, 0x36]),
            ("\u{1F600}".to_string(), false)
        );
        assert_eq!(
            encode("\u{1F600}", false).unwrap(),
            [0x94, 0x39, 0xFC, 0x36]
        );
        assert_eq!(
            decode(&[0x90, 0x30, 0x81, 0x30]),
            ("\u{10000}".to_string(), false)
        );
        assert_eq!(
            decode(&[0xE3, 0x32, 0x9A, 0x35]),
            ("\u{10FFFF}".to_string(), false)
        );
        assert_eq!(
            encode("\u{10FFFF}", false).unwrap(),
            [0xE3, 0x32, 0x9A, 0x35]
        );
        assert_eq!(
            decode(&[0xE3, 0x32, 0x9A, 0x36]),
            ("\u{FFFD}".to_string(), true)
        );
    }

    #[test]
    fn gbk_refuses_four_byte() {
        assert_eq!(encode("\u{1F600}", true), Err('\u{1F600}'));
        assert_eq!(encode("\u{80}", true), Err('\u{80}'));
        assert_eq!(encode("\u{FFFF}", true), Err('\u{FFFF}'));
    }

    #[test]
    fn e5e5_is_an_error() {
        assert_eq!(encode("\u{E5E5}", false), Err('\u{E5E5}'));
        assert_eq!(encode("\u{E5E5}", true), Err('\u{E5E5}'));
    }

    #[test]
    fn error_paths() {
        let bad = |s: &str| (s.to_string(), true);
        // Invalid lead.
        assert_eq!(decode(&[0xFF]), bad("\u{FFFD}"));
        // Bad trail: an ASCII trail is re-read, a non-ASCII one is swallowed.
        assert_eq!(decode(&[0x81, 0x3F]), bad("\u{FFFD}?"));
        assert_eq!(decode(&[0x81, 0x20]), bad("\u{FFFD} "));
        assert_eq!(decode(&[0x81, 0x7F]), bad("\u{FFFD}\u{7F}"));
        assert_eq!(decode(&[0x81, 0xFF]), bad("\u{FFFD}"));
        // Four-byte path: a bad third byte re-reads the second and the byte.
        assert_eq!(decode(&[0x81, 0x30, 0x41]), bad("\u{FFFD}0A"));
        assert_eq!(decode(&[0x81, 0x30, 0x20]), bad("\u{FFFD}0 "));
        // A bad fourth byte re-reads second, third and the byte; the third
        // (0x81) then leads a new sequence with the fourth.
        assert_eq!(decode(&[0x81, 0x30, 0x81, 0x41]), bad("\u{FFFD}0\u{4E04}"));
        // Truncations at end-of-queue.
        assert_eq!(decode(&[0x81]), bad("\u{FFFD}"));
        assert_eq!(decode(&[0x81, 0x30]), bad("\u{FFFD}"));
        assert_eq!(decode(&[0x81, 0x30, 0x81]), bad("\u{FFFD}"));
        // An unmapped pointer after a full four bytes consumes all four.
        assert_eq!(decode(&[0x84, 0x31, 0xA5, 0x30, 0x41]), bad("\u{FFFD}A"));
    }

    #[test]
    fn two_byte_round_trip() {
        let mut first = std::collections::HashMap::new();
        let mut count = 0;
        for (pointer, &cp) in GB18030.iter().enumerate() {
            if cp == 0 {
                continue;
            }
            let c = char::from_u32(cp).unwrap();
            let bytes = two_byte(pointer);
            assert_eq!(decode(&bytes), (c.to_string(), false), "pointer {pointer}");
            first.entry(cp).or_insert(pointer);
            count += 1;
            if c == '\u{E5E5}' {
                continue;
            }
            // The encoder uses the first pointer of a duplicated code point.
            let enc = encode(&c.to_string(), false).unwrap();
            assert_eq!(enc, two_byte(first[&cp]), "code point U+{cp:04X}");
            assert_eq!(decode(&enc).0, c.to_string());
        }
        assert!(count > 20000);
    }

    /// The first pointer of every four-byte run the vendor table lists.
    #[test]
    fn listed_four_byte_runs_round_trip() {
        for &(pointer, cp) in GB18030_RANGES.iter() {
            let c = char::from_u32(cp).unwrap();
            let b = [
                (pointer / 12600 + 0x81) as u8,
                (pointer / 1260 % 10 + 0x30) as u8,
                (pointer / 10 % 126 + 0x81) as u8,
                (pointer % 10 + 0x30) as u8,
            ];
            assert_eq!(decode(&b), (c.to_string(), false), "pointer {pointer}");
            assert_eq!(encode(&c.to_string(), false).unwrap(), b, "U+{cp:04X}");
        }
    }

    /// Every BMP scalar value either survives encode then decode, or is one
    /// of the exact set the encoder must refuse. This caught a generator that took the
    /// four-byte runs from ICU's .ucm alone, which omits the ~32,600 BMP
    /// mappings ICU handles algorithmically.
    #[test]
    fn bmp_round_trip_is_complete() {
        // Code points with no sequence of their own, which the encoder must
        // refuse rather than write as bytes that decode to something else:
        // - U+E5E5, refused by the standard itself;
        // - the private-use code points GB 18030-2005 displaced when it gave
        //   their two-byte sequences real characters (U+9FB4..9FBB,
        //   U+FE10..FE19);
        // - the private-use code points whose two-byte sequences ICU's 2005
        //   data maps to supplementary characters instead (see DEVIATIONS.md).
        const REFUSED: [u32; 25] = [
            0xE5E5, //
            0xE78D, 0xE78E, 0xE78F, 0xE790, 0xE791, 0xE792, 0xE793, 0xE794, 0xE795, 0xE796, 0xE81E,
            0xE826, 0xE82B, 0xE82C, 0xE832, 0xE843, 0xE854, 0xE864, //
            0xE816, 0xE817, 0xE818, 0xE831, 0xE83B, 0xE855,
        ];
        let mut refused = Vec::new();
        for c in (0x80u32..=0xFFFF).filter_map(char::from_u32) {
            match encode(&c.to_string(), false) {
                Ok(enc) => assert_eq!(decode(&enc), (c.to_string(), false), "U+{:04X}", c as u32),
                Err(_) => refused.push(c as u32),
            }
        }
        assert_eq!(
            refused,
            REFUSED
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>()
        );
        assert_eq!(
            decode(&[0x84, 0x31, 0xA4, 0x39]),
            ("\u{FFFF}".to_string(), false)
        );
    }

    fn decode_split(enc: &'static Encoding, bytes: &[u8], at: usize) -> (String, bool) {
        let mut d = enc.new_decoder_without_bom_handling();
        let mut s = String::new();
        let (_, _, e1) = d.decode_to_string(&bytes[..at], &mut s, false);
        let (_, _, e2) = d.decode_to_string(&bytes[at..], &mut s, true);
        (s, e1 || e2)
    }

    #[test]
    fn streaming_split_everywhere() {
        let inputs: [&[u8]; 4] = [
            &[
                0x61, 0xD6, 0xD0, 0x80, 0x94, 0x39, 0xFC, 0x36, 0x81, 0x30, 0x81, 0x30, 0xCE, 0xC4,
            ],
            &[0x81, 0x30, 0x41, 0x81, 0x20, 0x84, 0x31, 0xA5, 0x30, 0xFF],
            &[0x81, 0x30, 0x81, 0x41, 0x81],
            &[0xD6, 0xD0, 0x81, 0x30],
        ];
        for enc in [GB18030_ENC, GBK] {
            for input in inputs {
                let whole = decode_split(enc, input, input.len());
                for at in 0..=input.len() {
                    assert_eq!(
                        decode_split(enc, input, at),
                        whole,
                        "split at {at} of {input:02X?}"
                    );
                }
            }
        }
    }
}
