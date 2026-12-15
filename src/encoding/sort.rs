//! Keep one immutable set of article rules per scanning or screen thread.
//! A locale change or an edit to the word list invalidates it on next use.
use super::{
    Codecs, Mapping, convert,
    ffi::{self, SortLocale},
};
use crate::{
    catalog::{Prefixes, ffi::Alphabet, prefixes},
    settings::{Registry, ffi::Field},
};
use cxx::{CxxString, UniquePtr};
use std::{cell::RefCell, pin::Pin, rc::Rc};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct Rules {
    locale: UniquePtr<SortLocale>,
    words: Vec<Field>,
    articles: Box<Prefixes>,
}

impl Rules {
    fn load(words: &[Field]) -> Result<Self> {
        let mut locale = ffi::sort_locale()?;
        let mut alphabet = Alphabet {
            lower: [0; 256],
            space: [false; 256],
        };
        locale.alphabet(&mut alphabet.lower, &mut alphabet.space)?;
        let terms = words
            .iter()
            .map(|w| String::from_utf8(w.bytes.clone()))
            .collect::<std::result::Result<_, _>>()?;
        let articles = prefixes(terms, alphabet);
        if !articles.pattern().is_empty() {
            locale.pin_mut().compile(articles.pattern())?;
        }
        Ok(Self {
            locale,
            words: words.to_vec(),
            articles,
        })
    }

    fn current(settings: &Registry) -> Result<Rc<Self>> {
        thread_local! {
            static CACHE: RefCell<Option<Rc<Rules>>> = const { RefCell::new(None) };
        }
        let item = settings.setting("game/sorting_ignore");
        let item = item.get();
        item.check_list()?;
        let words = &item.value.text;
        CACHE.with(|cache| {
            if let Some(rules) = cache.borrow().as_ref()
                && rules.locale.current()
                && rules.words == *words
            {
                return Ok(Rc::clone(rules));
            }
            // Only publish successfully compiled rules. Keep this pair on
            // the same snapshot even if a conversion changes the locale.
            let rules = Rc::new(Self::load(words)?);
            cache.replace(Some(Rc::clone(&rules)));
            Ok(rules)
        })
    }

    fn key(&self, host: &Codecs, bytes: &[u8], mut out: Pin<&mut CxxString>) -> Result<()> {
        convert(host, bytes, &[], Mapping::Keep, out.as_mut())?;
        if self.articles.pattern().is_empty() {
            let sorted = self.articles.reorder(out.as_bytes());
            if !sorted.is_empty() {
                out.as_mut().clear();
                out.push_bytes(&sorted);
            }
        } else {
            self.locale.replace(out, "$3,$2")?;
        }
        Ok(())
    }
}

pub(crate) fn sort_keys(
    host: &Codecs,
    settings: &Registry,
    artist: &[u8],
    title: &[u8],
    artist_key: Pin<&mut CxxString>,
    title_key: Pin<&mut CxxString>,
) -> Result<()> {
    let rules = Rules::current(settings)?;
    rules.key(host, artist, artist_key)?;
    rules.key(host, title, title_key)
}
