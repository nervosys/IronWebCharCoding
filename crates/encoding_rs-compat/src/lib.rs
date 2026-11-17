//! A stand-in for the `encoding_rs` crate, backed by IronWebCharCoding.
//!
//! A workspace that wants `encoding_rs` out of its dependency tree — for
//! instance to avoid the BSD-3-Clause notice its WHATWG-derived tables carry —
//! points cargo here:
//!
//! ```toml
//! [patch.crates-io]
//! encoding_rs = { git = "https://github.com/nervosys/IronWebCharCoding" }
//! ```
//!
//! Every crate in that workspace that depends on `encoding_rs` 0.8 then
//! compiles against this facade instead. It covers the commonly used API:
//! `Encoding::for_label`, `for_bom`, `name`, `decode`,
//! `decode_with_bom_removal`, `decode_without_bom_handling`,
//! `decode_without_bom_handling_and_without_replacement`, `encode`,
//! `new_decoder*` / `new_encoder`, the streaming `decode_to_string` and
//! `encode_from_utf8_to_vec` families, and the encoding statics (`UTF_8`,
//! `SHIFT_JIS`, ...). Code using the buffer-oriented streaming calls
//! (`decode_to_utf8`, `decode_to_utf16`, ...) or the `mem` module will not
//! compile against it; that is deliberate, so a gap shows up at build time
//! rather than as different behaviour.

#![forbid(unsafe_code)]

pub use iron_webcharcoding::*;
