//! Reassemble native library diagnostics from the desktop stderr pipe.
//! Preserve the original bytes, including CRs, nulls and non-UTF-8 text.

#[derive(Default)]
pub struct Redirect {
    bytes: Vec<u8>,
    start: usize,
    end: usize,
    searched: usize,
    warning: bool,
    count: u32,
}

pub fn redirect() -> Box<Redirect> {
    Box::default()
}

impl Redirect {
    /// Discard consumed lines and keep a partial line across reads.
    pub fn feed(&mut self, data: &[u8]) {
        self.bytes.drain(..self.end);
        self.searched -= self.end;
        self.start = 0;
        self.end = 0;
        self.bytes.extend_from_slice(data);
    }

    pub fn advance(&mut self) -> bool {
        while let Some(n) = self.bytes[self.searched..].iter().position(|&b| b == b'\n') {
            self.start = self.end;
            self.end = self.searched + n + 1;
            self.searched = self.end;
            let line = self.text();
            // The console logger also writes errors to this pipe. Never
            // forward those again, or break an indented continuation.
            if line.get(9..13) == Some(b"]:::") || line.windows(8).any(|s| s == b" / ERROR") {
                continue;
            }
            self.warning = line.windows(4).any(|s| s == b"rror")
                || (self.warning && line.first() == Some(&b' '));
            self.count = self.count.wrapping_add(1);
            return true;
        }
        self.searched = self.bytes.len();
        false
    }

    pub fn text(&self) -> &[u8] {
        &self.bytes[self.start..self.end.saturating_sub(1)]
    }

    pub fn warning(&self) -> bool {
        self.warning
    }

    pub fn count(&self) -> u32 {
        self.count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_read_boundary_preserves_diagnostics_and_filters_console_echo() {
        let input = b"\nabc\r\nX Error\n[00:00:00]:::echo\n / ERROR\n  continued\n\xff\0\n partial";
        for size in 1..=input.len() {
            let mut reader = redirect();
            let mut output = Vec::new();
            for block in input.chunks(size) {
                reader.feed(block);
                while reader.advance() {
                    output.push((reader.warning(), reader.text().to_vec()));
                }
            }
            assert_eq!(
                output,
                [
                    (false, vec![]),
                    (false, b"abc\r".to_vec()),
                    (true, b"X Error".to_vec()),
                    (true, b"  continued".to_vec()),
                    (false, vec![0xff, 0]),
                ]
            );
            assert_eq!(reader.count(), 5);
        }
    }
}
