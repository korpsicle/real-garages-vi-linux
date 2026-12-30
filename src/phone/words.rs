//! The app's texts in the player's language. English is in the code, where it's used, and is the key, as on upstream's
//! page: `t("{n} free", &[("n", "3")])`. The other languages are upstream's `lang/<code>.json`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;

pub type Words = HashMap<String, String>;

thread_local! {
    // the app lives on one thread
    static WORDS: RefCell<Words> = RefCell::default();
}

/// The words of `code` from the app's folder.
pub fn load(folder: &Path, code: &str) -> Result<Words, String> {
    if code.is_empty() || !code.bytes().all(|b| b.is_ascii_lowercase()) {
        return Err(format!("no language is called {code:?}"));
    }
    let file = folder.join("lang").join(format!("{code}.json"));
    let text = std::fs::read(&file).map_err(|e| format!("no words for {code}: {e}"))?;
    serde_json::from_slice(&text).map_err(|e| format!("no words for {code}: {e}"))
}

/// What texts are said in from here on; with no words, English.
pub fn speak(words: Words) {
    WORDS.with(|w| *w.borrow_mut() = words);
}

/// `english` in the player's language, with its {names} filled in. What isn't translated stays English.
pub fn t(english: &str, args: &[(&str, &str)]) -> String {
    WORDS.with(|words| {
        let words = words.borrow();
        let said = words.get(english).filter(|w| !w.is_empty());
        fill(said.map_or(english, String::as_str), args)
    })
}

/// The same for a text without names.
pub fn tr(english: &str) -> String {
    t(english, &[])
}

fn fill(text: &str, args: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        rest = &rest[open..];
        let Some(close) = rest.find('}') else { break };
        match args.iter().find(|(name, _)| *name == &rest[1..close]) {
            Some((_, value)) => out.push_str(value),
            None => out.push_str(&rest[..=close]),
        }
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_filled_in_and_the_rest_stays() {
        assert_eq!(
            fill("{n} of {what}", &[("n", "{what}")]),
            "{what} of {what}"
        );
        assert_eq!(fill("a { b", &[]), "a { b");
        speak(Words::from([(
            "{n} free".to_owned(),
            "{n} libres".to_owned(),
        )]));
        assert_eq!(t("{n} free", &[("n", "2")]), "2 libres");
        assert_eq!(tr("Full"), "Full", "not translated");
        speak(Words::new());
        assert_eq!(t("{n} free", &[("n", "2")]), "2 free");
    }

    #[test]
    fn a_language_is_a_short_name() {
        let here = Path::new(".");
        for code in ["", "../fr", "FR", "xx"] {
            assert!(load(here, code).is_err(), "{code}");
        }
    }
}
