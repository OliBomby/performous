//! Shared XML input and libxml-compatible escaping.
use crate::library::path;
use std::fs;
use std::io::{self, Write};

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "xml")]
pub(crate) mod ffi {
    // SAFETY: ICU reads both inputs synchronously and returns an owned UTF-8 string.
    unsafe extern "C++" {
        include!("xmlcodec.hh");
        type Decoder;
        fn transcode(self: &Decoder, bytes: &[u8], encoding: &str) -> Result<String>;
    }

    extern "Rust" {
        fn read_document(filename: &[u8], decoder: &Decoder) -> Result<String>;
    }
}

pub fn xml_encoding(bytes: &[u8]) -> String {
    let Some(input) = bytes.strip_prefix(b"<?xml") else {
        return String::new();
    };
    let Some(end) = input.iter().position(|&b| b == b'?') else {
        return String::new();
    };
    let Ok(declaration) = std::str::from_utf8(&input[..end]) else {
        return String::new();
    };
    let Some((_, rest)) = declaration.split_once("encoding") else {
        return String::new();
    };
    let Some(value) = rest.trim_ascii_start().strip_prefix('=') else {
        return String::new();
    };
    let mut chars = value.trim_ascii_start().chars();
    let Some(quote @ ('\'' | '"')) = chars.next() else {
        return String::new();
    };
    let Some((encoding, _)) = chars.as_str().split_once(quote) else {
        return String::new();
    };
    if encoding.eq_ignore_ascii_case("utf-8") || encoding.eq_ignore_ascii_case("utf8") {
        String::new()
    } else {
        encoding.into()
    }
}

pub fn read_xml(filename: &[u8]) -> io::Result<Vec<u8>> {
    let path = path(filename)?;
    if !path.is_file() {
        return Err(io::Error::other("Expected a regular XML file"));
    }
    fs::read(path)
}

pub(crate) fn read_document(filename: &[u8], decoder: &ffi::Decoder) -> Result<String, String> {
    let bytes = read_xml(filename).map_err(|e| e.to_string())?;
    decode_document(bytes, |raw, encoding| {
        decoder.transcode(raw, encoding).map_err(|e| e.to_string())
    })
}

fn decode_document(
    bytes: Vec<u8>,
    transcode: impl FnOnce(&[u8], &str) -> Result<String, String>,
) -> Result<String, String> {
    let encoding = xml_encoding(&bytes);
    if encoding.is_empty() {
        String::from_utf8(bytes).map_err(|e| e.to_string())
    } else {
        transcode(&bytes, &encoding)
    }
}

// Match libxml's UTF-8 output, including whitespace references in attributes.
pub(crate) fn escape(out: &mut impl Write, text: &str, attribute: bool) -> io::Result<()> {
    let mut start = 0;
    for (index, byte) in text.bytes().enumerate() {
        let entity = match byte {
            b'&' => "&amp;",
            b'<' => "&lt;",
            b'>' => "&gt;",
            b'"' if attribute => "&quot;",
            b'\r' => "&#13;",
            b'\t' if attribute => "&#9;",
            b'\n' if attribute => "&#10;",
            b'\t' | b'\n' => continue,
            0..=31 => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Invalid XML control character",
                ));
            }
            _ => continue,
        };
        out.write_all(&text.as_bytes()[start..index])?;
        out.write_all(entity.as_bytes())?;
        start = index + 1;
    }
    out.write_all(&text.as_bytes()[start..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_uses_the_original_buffer_and_rejects_invalid_bytes() {
        for text in ["<name>舞台</name>", "<?xml encoding='Utf8'?><x/>"] {
            let bytes = text.as_bytes().to_vec();
            let start = bytes.as_ptr();
            let document = decode_document(bytes, |_, _| unreachable!()).unwrap();
            assert_eq!(document, text);
            assert_eq!(document.as_ptr(), start);
        }
        assert!(decode_document(vec![0xff], |_, _| unreachable!()).is_err());
    }

    #[test]
    fn legacy_xml_passes_the_whole_file_to_the_declared_converter() {
        let bytes = b"<?xml version='1.0' encoding='ISO-8859-1'?><name>caf\xe9</name>";
        let text = decode_document(bytes.to_vec(), |raw, encoding| {
            assert_eq!(raw, bytes);
            assert_eq!(encoding, "ISO-8859-1");
            Ok(raw.iter().copied().map(char::from).collect())
        })
        .unwrap();
        assert!(text.ends_with("<name>café</name>"));
        let error = decode_document(bytes.to_vec(), |_, _| Err("conversion failed".into()));
        assert_eq!(error.unwrap_err(), "conversion failed");
    }
}
