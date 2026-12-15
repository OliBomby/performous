//! Windows folder sort keys for the MinGW desktop build.

// Build one flat buffer for the sort. Each comparison inspects just two
// slices and does not have to decode a filename or allocate a path.
pub(super) fn order<'a>(
    folders: impl ExactSizeIterator<Item = Option<&'a [u8]>>,
) -> Result<Vec<usize>, String> {
    let mut paths = Vec::new();
    let mut ranks = Vec::with_capacity(folders.len());
    for (i, folder) in folders.enumerate() {
        let start = paths.len();
        if let Some(bytes) = folder {
            append(
                std::str::from_utf8(bytes).map_err(|e| e.to_string())?,
                &mut paths,
            );
        }
        ranks.push((start..paths.len(), i));
    }
    ranks.sort_by_key(|(range, _)| &paths[range.clone()]);
    Ok(ranks.into_iter().map(|(_, i)| i).collect())
}

fn append(path: &str, output: &mut Vec<u16>) {
    // libstdc++ on MinGW treats a single wide unit followed by ':' as
    // the root name. Compare that first, then the root directory flag,
    // then components. A final separator adds an empty component.
    let mut units = path.encode_utf16().peekable();
    if units.clone().nth(1) == Some(b':' as u16) {
        output.extend(units.by_ref().take(2));
    }
    output.push(0);
    let separator = |unit: u16| unit == b'/' as u16 || unit == b'\\' as u16;
    output.push(u16::from(units.peek().copied().is_some_and(separator)));
    let mut between = true;
    for unit in units {
        if separator(unit) {
            if !between {
                output.push(0);
            }
            between = true;
        } else {
            output.push(unit);
            between = false;
        }
    }
}

#[test]
fn mingw_paths_keep_native_drive_separator_and_surrogate_order() {
    // Captured with stable_sort and path::compare in the Windows build.
    let names = [
        "",
        "a",
        "a/",
        "a//",
        "a\\",
        "a.",
        "a/b",
        "a\\b",
        "a//b",
        "a//.",
        "/",
        "//",
        "/a",
        "\\a",
        "//a",
        "//server/share",
        "\\\\server\\share",
        "c:",
        "c:/",
        "C:/",
        "C:",
        "C:rel",
        "C:\\abs",
        "C:/abs",
        "C:/abs/",
        "Z:/x",
        "z:/a",
        "1:/a",
        "\\\\?\\C:\\abs",
        "//?/C:/abs",
        "\\\\.\\COM1",
        "//./COM1",
        "a/𐀀",
        "a/\u{e000}",
        "a/€",
    ];
    let order = order(names.iter().map(|name| Some(name.as_bytes()))).unwrap();
    assert_eq!(
        order,
        [
            0, 1, 2, 3, 4, 9, 6, 7, 8, 34, 32, 33, 5, 10, 11, 30, 31, 28, 29, 12, 13, 14, 15, 16,
            27, 20, 21, 19, 22, 23, 24, 25, 17, 18, 26
        ]
    );
}
