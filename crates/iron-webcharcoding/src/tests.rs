//! Crate-level behaviour shared by every encoding. Per-family tests live in
//! each family's module.

use crate::*;

#[test]
fn every_ascii_compatible_encoding_round_trips_ascii() {
    for &encoding in ALL {
        if !encoding.is_ascii_compatible() {
            continue;
        }
        let text = "The quick brown fox, 0123456789 !\"#$%&'()*+,-./";
        let (bytes, _, unmappable) = encoding.encode(text);
        assert!(!unmappable, "{}", encoding.name());
        let (back, had_errors) = encoding.decode_without_bom_handling(&bytes);
        assert_eq!(back, text, "{}", encoding.name());
        assert!(!had_errors);
    }
}

#[test]
fn utf8_replaces_each_maximal_invalid_prefix_once() {
    // A truncated three-byte sequence; a lone continuation byte; C0 (never
    // valid, so it and its continuation are two errors); a surrogate, refused
    // at its second byte, after which the two continuations are lone.
    let (text, had_errors) =
        UTF_8.decode_without_bom_handling(b"a\xE2\x82b\x80c\xC0\xAFd\xED\xA0\x80e");
    assert!(had_errors);
    assert_eq!(
        text,
        "a\u{FFFD}b\u{FFFD}c\u{FFFD}\u{FFFD}d\u{FFFD}\u{FFFD}\u{FFFD}e"
    );
}

#[test]
fn a_truncated_sequence_at_the_end_is_one_replacement() {
    let (text, had_errors) = UTF_8.decode_without_bom_handling(b"ok\xF0\x9F\x98");
    assert!(had_errors);
    assert_eq!(text, "ok\u{FFFD}");
}

#[test]
fn valid_utf8_is_borrowed_not_copied() {
    let (text, _) = UTF_8.decode_without_bom_handling("héllo".as_bytes());
    assert!(matches!(text, std::borrow::Cow::Borrowed(_)));
}

#[test]
fn a_bom_overrides_the_requested_encoding() {
    let (text, used, _) = WINDOWS_1252.decode(b"\xEF\xBB\xBFcaf\xC3\xA9");
    assert_eq!(used, UTF_8);
    assert_eq!(text, "café");
    let (text, had_errors) = UTF_8.decode_with_bom_removal(b"\xEF\xBB\xBFx");
    assert_eq!((text.as_ref(), had_errors), ("x", false));
    let (text, _) = UTF_8.decode_without_bom_handling(b"\xEF\xBB\xBFx");
    assert_eq!(text, "\u{FEFF}x");
}

#[test]
fn windows_1252_decodes_its_whole_upper_half() {
    let (text, had_errors) = WINDOWS_1252.decode_without_bom_handling(b"\x80\x81\x9F\xE9");
    assert!(
        !had_errors,
        "Windows maps the undefined C1 positions to C1 controls"
    );
    assert_eq!(text, "\u{20AC}\u{81}\u{178}\u{E9}");
}

#[test]
fn unmappable_characters_become_html_references() {
    let (bytes, output, unmappable) = WINDOWS_1252.encode("a\u{65E5}b");
    assert_eq!(output, WINDOWS_1252);
    assert!(unmappable);
    assert_eq!(&*bytes, b"a&#26085;b");
}

#[test]
fn utf16_and_replacement_encode_as_utf8() {
    assert_eq!(UTF_16LE.output_encoding(), UTF_8);
    assert_eq!(REPLACEMENT.output_encoding(), UTF_8);
    assert_eq!(&*UTF_16BE.encode("é").0, "é".as_bytes());
}

#[test]
fn x_user_defined_round_trips_every_byte() {
    let all: Vec<u8> = (0..=255).collect();
    let (text, had_errors) = X_USER_DEFINED.decode_without_bom_handling(&all);
    assert!(!had_errors);
    let (bytes, _, unmappable) = X_USER_DEFINED.encode(&text);
    assert!(!unmappable);
    assert_eq!(&*bytes, &all[..]);
}

#[test]
fn single_byte_encodings_round_trip_every_mapped_byte() {
    for &encoding in ALL {
        let Variant::SingleByte(index) = encoding.variant else {
            continue;
        };
        let bytes: Vec<u8> = (0x80..=0xFFu8)
            .filter(|b| index[usize::from(b - 0x80)] != 0)
            .collect();
        let (text, had_errors) = encoding.decode_without_bom_handling(&bytes);
        assert!(!had_errors, "{}", encoding.name());
        let (back, _, unmappable) = encoding.encode(&text);
        assert!(!unmappable, "{}", encoding.name());
        // Two bytes may share a code point, and then the first wins on
        // encode; decoding again must still give the same text.
        let (again, _) = encoding.decode_without_bom_handling(&back);
        assert_eq!(again, text, "{}", encoding.name());
    }
}

#[test]
fn streaming_decode_matches_whole_buffer_decode_at_every_split() {
    let input = "Größe: 日本語 — ✓".as_bytes();
    for split in 0..=input.len() {
        let mut decoder = UTF_8.new_decoder();
        let mut out = String::new();
        decoder.decode_to_string(&input[..split], &mut out, false);
        decoder.decode_to_string(&input[split..], &mut out, true);
        assert_eq!(out, "Größe: 日本語 — ✓", "split at {split}");
    }
}

#[test]
fn streaming_without_replacement_stops_and_resumes() {
    let mut decoder = UTF_8.new_decoder_without_bom_handling();
    let mut out = String::new();
    let (result, read) = decoder.decode_to_string_without_replacement(b"ab\xFFcd", &mut out, true);
    assert_eq!(
        (result, read, out.as_str()),
        (DecoderResult::Malformed(1, 0), 3, "ab")
    );
    let (result, read) = decoder.decode_to_string_without_replacement(b"cd", &mut out, true);
    assert_eq!(
        (result, read, out.as_str()),
        (DecoderResult::InputEmpty, 2, "abcd")
    );
}

#[test]
fn every_encoding_has_a_label_and_a_unique_name() {
    let mut names: Vec<_> = ALL.iter().map(|e| e.name()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), ALL.len());
    for &encoding in ALL {
        assert!(
            labels::all().iter().any(|(_, e)| *e == encoding),
            "{}",
            encoding.name()
        );
    }
}

// ---- EUC-KR ----

#[test]
fn euc_kr_decodes_hangul() {
    let (bytes, _, unmappable) = EUC_KR.encode("한국어");
    assert!(!unmappable);
    assert_eq!(&*bytes, b"\xC7\xD1\xB1\xB9\xBE\xEE");
    let (text, had_errors) = EUC_KR.decode_without_bom_handling(&bytes);
    assert_eq!(text, "한국어");
    assert!(!had_errors);
}

#[test]
fn euc_kr_uhc_extension_syllable() {
    // U+B620 is outside KS X 1001; it needs a UHC trail byte below 0xA1.
    let (bytes, _, unmappable) = EUC_KR.encode("똠");
    assert!(!unmappable);
    assert_eq!(bytes.len(), 2);
    assert!(bytes[1] < 0xA1);
    let (text, had_errors) = EUC_KR.decode_without_bom_handling(&bytes);
    assert_eq!(text, "똠");
    assert!(!had_errors);
}

#[test]
fn euc_kr_error_paths() {
    // An ASCII trail byte that is not a valid trail is read again as ASCII.
    let (text, e) = EUC_KR.decode_without_bom_handling(b"\xB0\x0AZ");
    assert!(e);
    assert_eq!(text, "\u{FFFD}\nZ");
    // A non-ASCII invalid trail byte is consumed with the lead.
    let (text, e) = EUC_KR.decode_without_bom_handling(b"\xB0\xFFa");
    assert!(e);
    assert_eq!(text, "\u{FFFD}a");
    // 0x80 and 0xFF are never valid; a truncated lead at the end is an error.
    let (text, e) = EUC_KR.decode_without_bom_handling(b"\x80\xFFa\xC7");
    assert!(e);
    assert_eq!(text, "\u{FFFD}\u{FFFD}a\u{FFFD}");
}

#[test]
fn euc_kr_round_trips_every_pointer() {
    use crate::tables::euc_kr::EUC_KR as TABLE;
    let mut checked = 0;
    for (pointer, &cp) in TABLE.iter().enumerate() {
        if cp == 0 {
            continue;
        }
        let c = char::from_u32(u32::from(cp)).unwrap();
        let lead = (pointer / 190 + 0x81) as u8;
        let trail = (pointer % 190 + 0x41) as u8;
        let pair = [lead, trail];
        let (text, had_errors) = EUC_KR.decode_without_bom_handling(&pair);
        assert!(!had_errors, "{pointer}");
        assert_eq!(text, c.to_string());
        // Encoding gives the first pointer for the code point; if this one is
        // a duplicate, the bytes differ but must decode to the same char.
        let s = c.to_string();
        let (back, _, unmappable) = EUC_KR.encode(&s);
        assert!(!unmappable);
        if back.as_ref() != [lead, trail] {
            let first = TABLE.iter().position(|&v| v == cp).unwrap();
            assert!(first < pointer, "{pointer}");
        }
        let (again, _) = EUC_KR.decode_without_bom_handling(&back);
        assert_eq!(again, s);
        checked += 1;
    }
    assert!(checked > 17000);
}

#[test]
fn euc_kr_unmappable_becomes_a_reference() {
    let (bytes, _, unmappable) = EUC_KR.encode("a\u{1F600}");
    assert!(unmappable);
    assert_eq!(&*bytes, b"a&#128512;");
}

fn decode_split(encoding: &'static Encoding, bytes: &[u8], at: usize) -> (String, bool) {
    let mut decoder = encoding.new_decoder_without_bom_handling();
    let mut out = String::new();
    let (_, _, e1) = decoder.decode_to_string(&bytes[..at], &mut out, false);
    let (_, _, e2) = decoder.decode_to_string(&bytes[at..], &mut out, true);
    (out, e1 || e2)
}

#[test]
fn euc_kr_streaming_split_everywhere() {
    for input in [
        &b"\xC7\xD1\xB1\xB9\xBE\xEEabc\xB0A\xC7"[..],
        &b"a\xB0\x0Ab\xFF"[..],
    ] {
        let (whole, we) = EUC_KR.decode_without_bom_handling(input);
        for at in 0..=input.len() {
            let (text, e) = decode_split(EUC_KR, input, at);
            assert_eq!(text, whole, "split {at}");
            assert_eq!(e, we, "split {at}");
        }
    }
}

// ---- UTF-16 ----

#[test]
fn utf16_decodes_both_orders_with_surrogate_pairs() {
    let le = b"a\x00\x42\x30\x3D\xD8\x00\xDE"; // a, U+3042, U+1F600
    let be = b"\x00a\x30\x42\xD8\x3D\xDE\x00";
    let (t, e) = UTF_16LE.decode_without_bom_handling(le);
    assert_eq!((t.as_ref(), e), ("a\u{3042}\u{1F600}", false));
    let (t, e) = UTF_16BE.decode_without_bom_handling(be);
    assert_eq!((t.as_ref(), e), ("a\u{3042}\u{1F600}", false));
}

#[test]
fn utf16_unpaired_surrogates_and_odd_byte() {
    // Lead followed by a plain unit: the unit is kept.
    let (t, e) = UTF_16LE.decode_without_bom_handling(b"\x3D\xD8a\x00");
    assert!(e);
    assert_eq!(t, "\u{FFFD}a");
    // Lead followed by another lead, then a trail: error, then a pair.
    let (t, e) = UTF_16BE.decode_without_bom_handling(b"\xD8\x3D\xD8\x3D\xDE\x00");
    assert!(e);
    assert_eq!(t, "\u{FFFD}\u{1F600}");
    // Lone trail.
    let (t, e) = UTF_16BE.decode_without_bom_handling(b"\xDE\x00\x00a");
    assert!(e);
    assert_eq!(t, "\u{FFFD}a");
    // Lead at the end of input.
    let (t, e) = UTF_16LE.decode_without_bom_handling(b"a\x00\x3D\xD8");
    assert!(e);
    assert_eq!(t, "a\u{FFFD}");
    // Odd final byte.
    let (t, e) = UTF_16LE.decode_without_bom_handling(b"a\x00b");
    assert!(e);
    assert_eq!(t, "a\u{FFFD}");
    // Lead surrogate then an odd byte: one error only.
    let (t, e) = UTF_16LE.decode_without_bom_handling(b"\x3D\xD8\x00");
    assert!(e);
    assert_eq!(t, "\u{FFFD}");
}

#[test]
fn utf16_streaming_split_everywhere() {
    let inputs: [(&'static Encoding, &[u8]); 4] = [
        (UTF_16LE, b"a\x00\x42\x30\x3D\xD8\x00\xDE!\x00"),
        (UTF_16BE, b"\x00a\x30\x42\xD8\x3D\xDE\x00\x00!"),
        (UTF_16LE, b"\x3D\xD8a\x00\x00\xDE\x3D\xD8\x3D\xD8x"),
        (UTF_16BE, b"\xD8\x3D\x00a\xDE\x00\xD8"),
    ];
    for (encoding, input) in inputs {
        let (whole, we) = encoding.decode_without_bom_handling(input);
        for at in 0..=input.len() {
            let (text, e) = decode_split(encoding, input, at);
            assert_eq!(text, whole, "{} split {at}", encoding.name());
            assert_eq!(e, we, "{} split {at}", encoding.name());
        }
    }
}

// ---- BOM handling ----

#[test]
fn bom_switches_to_utf16() {
    let (t, enc, e) = UTF_8.decode(b"\xFF\xFEa\x00");
    assert_eq!((t.as_ref(), enc, e), ("a", UTF_16LE, false));
    let (t, enc, e) = UTF_8.decode(b"\xFE\xFF\x00a");
    assert_eq!((t.as_ref(), enc, e), ("a", UTF_16BE, false));
    let (t, enc, _) = UTF_8.decode(b"\xEF\xBB\xBFa");
    assert_eq!((t.as_ref(), enc), ("a", UTF_8));
}

#[test]
fn bom_removal_strips_only_the_matching_bom() {
    let (t, _) = UTF_16LE.decode_with_bom_removal(b"\xFF\xFEa\x00");
    assert_eq!(t, "a");
    // The BE BOM is not this encoding's: read as LE units U+FFFE, U+6100.
    let (t, _) = UTF_16LE.decode_with_bom_removal(b"\xFE\xFF\x00a");
    assert_eq!(t, "\u{FFFE}\u{6100}");
    let (t, _) = UTF_16BE.decode_with_bom_removal(b"\xFE\xFF\x00a");
    assert_eq!(t, "a");
    let (t, e) = UTF_8.decode_with_bom_removal(b"\xFF\xFEa");
    assert!(e);
    assert_eq!(t, "\u{FFFD}\u{FFFD}a");
}

#[test]
fn streaming_bom_sniffing_with_every_split() {
    let cases: [(&[u8], &str, &'static Encoding); 3] = [
        (b"\xFF\xFEa\x00\x3D\xD8\x00\xDE", "a\u{1F600}", UTF_16LE),
        (b"\xFE\xFF\x00a\xD8\x3D\xDE\x00", "a\u{1F600}", UTF_16BE),
        (b"\xEF\xBB\xBFh\xC3\xA9", "h\u{E9}", UTF_8),
    ];
    for (input, expected, enc) in cases {
        for at in 0..=input.len() {
            let mut d = UTF_8.new_decoder();
            let mut out = String::new();
            d.decode_to_string(&input[..at], &mut out, false);
            let (_, _, e) = d.decode_to_string(&input[at..], &mut out, true);
            assert_eq!(out, expected, "split {at}");
            assert!(!e);
            assert_eq!(d.encoding(), enc, "split {at}");
        }
    }
}

#[test]
fn streaming_bom_removal() {
    let mut d = UTF_16LE.new_decoder_with_bom_removal();
    let mut out = String::new();
    d.decode_to_string(b"\xFF", &mut out, false);
    d.decode_to_string(b"\xFEa\x00", &mut out, true);
    assert_eq!(out, "a");
    let mut d = UTF_16LE.new_decoder_with_bom_removal();
    let mut out = String::new();
    d.decode_to_string(b"\xFE\xFF\x00a", &mut out, true);
    assert_eq!(out, "\u{FFFE}\u{6100}");
}

// ---- replacement ----

#[test]
fn replacement_is_one_error_for_any_input() {
    let (t, e) = REPLACEMENT.decode_without_bom_handling(b"");
    assert_eq!((t.as_ref(), e), ("", false));
    for input in [&b"a"[..], b"hello world", b"\xFF\x00\x80"] {
        let (t, e) = REPLACEMENT.decode_without_bom_handling(input);
        assert_eq!(t, "\u{FFFD}");
        assert!(e);
    }
    // Streaming: one error in total, however the input is split.
    let mut d = REPLACEMENT.new_decoder_without_bom_handling();
    let mut out = String::new();
    d.decode_to_string(b"ab", &mut out, false);
    d.decode_to_string(b"cd", &mut out, false);
    d.decode_to_string(b"", &mut out, true);
    assert_eq!(out, "\u{FFFD}");
}
