//! Move an initial article after the rest of a song title or artist name.
//! The original matcher operates on bytes with the current C++ locale.
use super::ffi::Alphabet;

pub struct Prefixes {
    alphabet: Alphabet,
    terms: Vec<Vec<u8>>,
    pattern: String,
}

pub fn prefixes(terms: Vec<String>, alphabet: Alphabet) -> Box<Prefixes> {
    // Configured terms are raw ECMAScript alternatives. The native builder
    // compares by value with the first and last term when adding delimiters,
    // so repeated endpoints may produce a different or invalid expression.
    let mut pattern = String::new();
    if terms.iter().enumerate().any(|(i, term)| {
        (i != 0 && term == &terms[0])
            || (i + 1 != terms.len() && Some(term) == terms.last())
            || term.bytes().any(|c| br"\^$.|?*+()[]{}".contains(&c))
    }) {
        pattern.push_str("^((");
        for term in &terms {
            if Some(term) != terms.first() {
                pattern.push('|');
            }
            pattern.push_str(term);
            if Some(term) == terms.last() {
                pattern.push_str(r")\s(.+))$");
            }
        }
    }
    let folded = terms
        .into_iter()
        .map(|term| {
            let mut bytes = term.into_bytes();
            for b in &mut bytes {
                *b = alphabet.lower[usize::from(*b)];
            }
            bytes
        })
        .collect();
    Box::new(Prefixes {
        alphabet,
        terms: folded,
        pattern,
    })
}

impl Prefixes {
    /// Nonempty only for settings that require the platform regex engine.
    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    /// An empty result means the existing bytes can be retained as-is.
    pub fn reorder(&self, value: &[u8]) -> Vec<u8> {
        for term in &self.terms {
            let n = term.len();
            if value.len() < n + 2 || !self.alphabet.space[usize::from(value[n])] {
                continue;
            }
            let prefix = &value[..n];
            let rest = &value[n + 1..];
            if !prefix
                .iter()
                .zip(term)
                .all(|(&c, &b)| self.alphabet.lower[usize::from(c)] == b)
                || rest.iter().any(|b| matches!(b, b'\r' | b'\n'))
            {
                continue;
            }
            let mut out = Vec::with_capacity(value.len());
            out.extend_from_slice(rest);
            out.push(b',');
            out.extend_from_slice(prefix);
            return out;
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn matcher(words: &[&str]) -> Box<Prefixes> {
        prefixes(
            words.iter().map(|v| String::from(*v)).collect(),
            Alphabet {
                lower: std::array::from_fn(|i| (i as u8).to_ascii_lowercase()),
                space: std::array::from_fn(|i| (i as u8).is_ascii_whitespace() || i == 11),
            },
        )
    }

    #[test]
    fn articles_use_original_case_and_consume_one_space() {
        let p = matcher(&["The", "The Big", "A", "Él"]);
        assert!(p.pattern().is_empty());
        assert_eq!(p.reorder(b"THE Big Band"), b"Big Band,THE");
        assert_eq!(p.reorder(b"a  song"), b" song,a");
        assert_eq!(p.reorder(b"The\nTune"), b"Tune,The");
        assert_eq!(p.reorder("ÉL gato".as_bytes()), "gato,ÉL".as_bytes());
        for v in ["The", "The ", "The song\n", " The song", "él gato"] {
            assert!(p.reorder(v.as_bytes()).is_empty());
        }
    }

    #[test]
    fn custom_expressions_preserve_native_delimiters() {
        assert_eq!(matcher(&["[Aa]", "b.r"]).pattern(), r"^(([Aa]|b.r)\s(.+))$");
        assert_eq!(
            matcher(&["A", "B", "A"]).pattern(),
            r"^((A)\s(.+))$|BA)\s(.+))$"
        );
    }

    #[test]
    fn no_ignored_words_preserves_the_original_sort_keys() {
        let p = matcher(&[]);
        assert!(p.pattern().is_empty());
        assert!(p.reorder(b"The Band").is_empty());
    }
}
