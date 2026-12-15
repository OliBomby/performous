//! Encoding policy for song files, catalog keys and device labels.
//! Keep raw bytes intact on the UTF-8 fast path, including malformed input.
//! The chart parser validates the result when it needs a Rust string.
use crate::logging::{
    ffi::{Level, System},
    record,
};
mod sort;
use ffi::{Codecs, Mapping};
use sort::sort_keys;
use std::pin::Pin;

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "encoding")]
pub mod ffi {
    #[derive(PartialEq, Eq)]
    enum Mapping {
        Keep,
        Lower,
        Upper,
        Title,
    }
    extern "C++" {
        include!("performous-core/src/settings.rs.h");
        #[namespace = "settings"]
        type Registry = crate::settings::Registry;
    }
    // SAFETY: The locale and its compiled expression are owned by one
    // thread. Native operations retain no references to the buffers.
    // ICU and CompactEncDet consume the byte ranges synchronously.
    // The host never retains the borrowed text, output or detection flag.
    unsafe extern "C++" {
        include!("encodinghost.hh");
        type SortLocale;
        fn sort_locale() -> Result<UniquePtr<SortLocale>>;
        fn current(self: &SortLocale) -> bool;
        fn alphabet(
            self: &SortLocale,
            lower: &mut [u8; 256],
            space: &mut [bool; 256],
        ) -> Result<()>;
        fn compile(self: Pin<&mut SortLocale>, pattern: &str) -> Result<()>;
        fn replace(self: &SortLocale, value: Pin<&mut CxxString>, format: &str) -> Result<()>;
        type Codecs;
        fn guess(self: &Codecs, text: &[u8], reliable: &mut bool) -> Result<String>;
        fn mapped(
            self: &Codecs,
            text: &[u8],
            charset: &str,
            mapping: Mapping,
            out: Pin<&mut CxxString>,
        ) -> Result<()>;
        fn equal(
            self: &Codecs,
            left: &[u8],
            left_charset: &str,
            right: &[u8],
            right_charset: &str,
        ) -> Result<bool>;
        fn rtl(self: &Codecs, text: &[u8], charset: &str) -> Result<bool>;
    }
    extern "Rust" {
        fn sort_keys(
            host: &Codecs,
            settings: &Registry,
            artist: &[u8],
            title: &[u8],
            artist_key: Pin<&mut CxxString>,
            title_key: Pin<&mut CxxString>,
        ) -> Result<()>;
        fn convert(
            host: &Codecs,
            bytes: &[u8],
            filename: &[u8],
            mapping: Mapping,
            out: Pin<&mut CxxString>,
        ) -> Result<()>;
        fn case_equal(host: &Codecs, left: &[u8], right: &[u8], assume_utf8: bool) -> Result<bool>;
        fn right_to_left(host: &Codecs, bytes: &[u8]) -> Result<bool>;
    }
}

const BOM: &[u8] = b"\xef\xbb\xbf";

fn sample(bytes: &[u8]) -> &[u8] {
    if bytes.len() > 256 {
        &bytes[..255]
    } else {
        bytes
    }
}

fn detect(
    bytes: &[u8],
    guess: impl FnOnce(&[u8]) -> Result<(String, bool), cxx::Exception>,
) -> Result<(&[u8], String), cxx::Exception> {
    if let Some(text) = bytes.strip_prefix(BOM) {
        return Ok((text, "UTF-8".into()));
    }
    let (charset, reliable) = guess(bytes)?;
    if !reliable {
        let mut msg = format!("Detected encoding={charset}, for text sample='").into_bytes();
        msg.extend_from_slice(sample(bytes));
        msg.extend_from_slice(b"' not reliable.");
        record(System::I18N, Level::Info, &msg);
    }
    Ok((bytes, charset))
}

fn source<'a>(host: &Codecs, bytes: &'a [u8]) -> Result<(&'a [u8], String), cxx::Exception> {
    detect(bytes, |text| {
        let mut reliable = false;
        let charset = host.guess(text, &mut reliable)?;
        Ok((charset, reliable))
    })
}

fn convert(
    host: &Codecs,
    bytes: &[u8],
    filename: &[u8],
    mapping: Mapping,
    mut out: Pin<&mut cxx::CxxString>,
) -> Result<(), cxx::Exception> {
    let (text, charset) = source(host, bytes)?;
    out.as_mut().clear();
    if charset == "UTF-8" {
        if mapping == Mapping::Keep {
            out.push_bytes(text);
            return Ok(());
        }
    } else if !filename.is_empty() {
        let mut msg = b"Filename=".to_vec();
        msg.extend_from_slice(filename);
        msg.extend_from_slice(
            format!(" does not seem to be UTF-8. Detected encoding={charset}").as_bytes(),
        );
        record(System::I18N, Level::Info, &msg);
    }
    host.mapped(text, &charset, mapping, out.as_mut())?;
    // A legacy decoder may emit its own leading signature.
    if let Some(stripped) = out.as_bytes().strip_prefix(BOM) {
        let bytes = stripped.to_vec();
        out.as_mut().clear();
        out.push_bytes(&bytes);
    }
    Ok(())
}

fn case_equal(
    host: &Codecs,
    left: &[u8],
    right: &[u8],
    assume_utf8: bool,
) -> Result<bool, cxx::Exception> {
    if left == right {
        return Ok(true);
    }
    // Detection still removes signatures and produces diagnostics in
    // assume-UTF8 mode. Only the decoder choice is overridden.
    let (a, ac) = source(host, left)?;
    let (b, bc) = source(host, right)?;
    if assume_utf8 {
        host.equal(a, "UTF-8", b, "UTF-8")
    } else {
        host.equal(a, &ac, b, &bc)
    }
}

fn right_to_left(host: &Codecs, bytes: &[u8]) -> Result<bool, cxx::Exception> {
    let (text, charset) = source(host, bytes)?;
    host.rtl(text, &charset)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_complete_initial_signature_bypasses_detection() {
        let (bytes, charset) = detect(b"\xef\xbb\xbf\xef\xbb\xbf\x80", |_| {
            panic!("unexpected detection")
        })
        .unwrap();
        assert_eq!(bytes, b"\xef\xbb\xbf\x80");
        assert_eq!(charset, "UTF-8");
        for raw in [b"\xef\xbb".as_slice(), b"x\xef\xbb\xbf", b""] {
            let (bytes, charset) = detect(raw, |s| {
                assert_eq!(s, raw);
                Ok(("windows-1252".into(), true))
            })
            .unwrap();
            assert_eq!(bytes, raw);
            assert_eq!(charset, "windows-1252");
        }
    }

    #[test]
    fn detector_diagnostic_keeps_raw_bytes_and_original_cutoff() {
        let data = [0xff; 257];
        assert_eq!(sample(&data[..256]), &data[..256]);
        assert_eq!(sample(&data), &data[..255]);
    }
}
