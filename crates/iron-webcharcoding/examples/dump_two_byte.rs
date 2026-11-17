//! Decode every one- and two-byte sequence of an encoding, one per line:
//! `HEX<TAB>CODEPOINTS` (space-separated hex) or `HEX<TAB>ERR`. Used by
//! `tools/crosscheck.py` to compare against an independent implementation.

use iron_webcharcoding::Encoding;

fn main() {
    let label = std::env::args()
        .nth(1)
        .expect("usage: dump_two_byte <label>");
    let encoding = Encoding::for_label(label.as_bytes()).expect("unknown label");
    let mut out = String::new();
    let mut emit = |bytes: &[u8]| {
        let text = encoding.decode_without_bom_handling_and_without_replacement(bytes);
        let hex: String = bytes.iter().map(|b| format!("{b:02X}")).collect();
        match text {
            Some(t) => {
                let cps: Vec<String> = t.chars().map(|c| format!("{:04X}", c as u32)).collect();
                out.push_str(&format!("{hex}\t{}\n", cps.join(" ")));
            }
            None => out.push_str(&format!("{hex}\tERR\n")),
        }
    };
    for b in 0x80..=0xFFu8 {
        emit(&[b]);
    }
    for lead in 0x81..=0xFEu8 {
        for trail in 0x40..=0xFEu8 {
            if trail != 0x7F {
                emit(&[lead, trail]);
            }
        }
    }
    print!("{out}");
}
