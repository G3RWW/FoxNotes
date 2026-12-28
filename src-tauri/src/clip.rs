//! The web clipper's `foxnotes://clip?url=…&title=…&text=…` links. Any website can open one, so
//! a link is checked and cut down here, and it only ever fills the capture window: nothing in
//! this file touches the vault.

use std::sync::Mutex;
use tauri::Url;

pub const SCHEME: &str = "foxnotes";

const MAX_URL: usize = 2_000;
const MAX_TITLE: usize = 300;
const MAX_TEXT: usize = 5_000;

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Clip {
    pub url: String,
    /// One line; empty when the link has none.
    pub title: String,
    /// The text selected on the page, with `\n` line breaks; empty when the link has none.
    pub text: String,
}

/// The clip waiting for the front end. Only the newest is kept.
#[derive(Default)]
pub struct PendingClip(Mutex<Option<Clip>>);

impl PendingClip {
    pub fn put(&self, clip: Clip) {
        if let Ok(mut pending) = self.0.lock() {
            *pending = Some(clip);
        }
    }

    pub fn take(&self) -> Option<Clip> {
        self.0.lock().ok()?.take()
    }
}

/// The clip in `link`, or nothing when it is not a well-formed clip of a web page. When a key is
/// repeated, the first one counts.
pub fn parse(link: &Url) -> Option<Clip> {
    let is_clip = link.scheme() == SCHEME
        && link.host_str() == Some("clip")
        && matches!(link.path(), "" | "/")
        && link.username().is_empty()
        && link.password().is_none()
        && link.port().is_none();
    if !is_clip {
        return None;
    }
    let value = |key: &str| {
        link.query_pairs()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
    };

    let url: String = value("url")?.chars().filter(|c| !c.is_control()).collect();
    let url = Url::parse(&url).ok()?;
    if !matches!(url.scheme(), "http" | "https") || url.as_str().len() > MAX_URL {
        return None;
    }
    let title = value("title").unwrap_or_default();
    let text = value("text").unwrap_or_default();
    Some(Clip {
        url: url.into(),
        title: clean(&title.replace(['\r', '\n'], " "), MAX_TITLE),
        text: clean(&text.replace("\r\n", "\n").replace('\r', "\n"), MAX_TEXT),
    })
}

/// `text` without control characters other than line breaks, at most `max` characters long. A tab
/// becomes a space, so the words around it stay apart.
fn clean(text: &str, max: usize) -> String {
    let kept: String = text
        .replace('\t', " ")
        .chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .collect();
    let cut: String = kept.trim().chars().take(max).collect();
    cut.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(link: &str) -> Option<Clip> {
        parse(&Url::parse(link).unwrap())
    }

    /// The same link the bookmark makes: every value percent-encoded.
    fn link(pairs: &[(&str, &str)]) -> String {
        let mut url = Url::parse("foxnotes://clip").unwrap();
        url.query_pairs_mut().extend_pairs(pairs);
        url.into()
    }

    #[test]
    fn reads_a_valid_link() {
        let want = Clip {
            url: "https://example.com/a?b=1&c=2#d".into(),
            title: "A page".into(),
            text: "one\ntwo".into(),
        };
        let query = "?url=https%3A%2F%2Fexample.com%2Fa%3Fb%3D1%26c%3D2%23d&title=A%20page&text=one%0D%0Atwo";
        assert_eq!(clip(&format!("foxnotes://clip{query}")), Some(want));
        // Some browsers add the slash.
        assert!(clip(&format!("foxnotes://clip/{query}")).is_some());
    }

    #[test]
    fn title_and_text_are_optional() {
        let got = clip("foxnotes://clip?url=http%3A%2F%2Fexample.com").unwrap();
        assert_eq!(got.url, "http://example.com/");
        assert_eq!((got.title.as_str(), got.text.as_str()), ("", ""));
    }

    #[test]
    fn ignores_links_that_are_not_clips() {
        let query = "?url=https%3A%2F%2Fexample.com";
        for start in [
            "foxnotes://save",
            "foxnotes://clip/more",
            "foxnotes://clip.example.com",
            "foxnotes://user@clip",
            "foxnotes://clip:80",
            "foxnotes:clip",
            "foxnotes:///clip",
            "https://clip",
        ] {
            assert_eq!(clip(&format!("{start}{query}")), None, "{start}");
        }
    }

    #[test]
    fn ignores_addresses_that_are_not_web_pages() {
        for url in [
            "javascript:alert(1)",
            "java\nscript:alert(1)",
            "file:///C:/Windows/win.ini",
            "data:text/html,hi",
            "foxnotes://clip",
            "example.com",
            "https://",
            "",
        ] {
            assert_eq!(clip(&link(&[("url", url), ("title", "x")])), None, "{url}");
        }
        assert_eq!(clip("foxnotes://clip?title=x"), None);
        assert_eq!(clip("foxnotes://clip"), None);
    }

    #[test]
    fn a_too_long_address_is_ignored_and_other_text_is_cut() {
        let page = |len: usize| format!("https://example.com/{}", "a".repeat(len - 20));
        assert!(clip(&link(&[("url", &page(2_000))])).is_some());
        assert_eq!(clip(&link(&[("url", &page(2_001))])), None);

        let long = "ž🦊".repeat(3_000);
        let got = clip(&link(&[
            ("url", "https://example.com"),
            ("title", &long),
            ("text", &long),
        ]))
        .unwrap();
        assert_eq!(got.title, "ž🦊".repeat(150));
        assert_eq!(got.text, "ž🦊".repeat(2_500));
    }

    #[test]
    fn control_characters_are_removed() {
        let got = clip(&link(&[
            ("url", "https://exa\u{0}mple.com/\r\na"),
            ("title", " a\u{0}b\r\nc\td\u{1b}\u{85} "),
            ("text", "\none\u{7}\r\n\r\ntwo\rthree\u{7f}\n"),
        ]))
        .unwrap();
        assert_eq!(got.url, "https://example.com/a");
        assert_eq!(got.title, "ab  c d");
        assert_eq!(got.text, "one\n\ntwo\nthree");
    }

    #[test]
    fn percent_encoded_lithuanian_text_is_decoded() {
        let got = clip(
            "foxnotes://clip?url=https%3A%2F%2Flt.wikipedia.org%2Fwiki%2F%25C5%25BDalgiris\
             &title=%C5%BDalgirio%20m%C5%AB%C5%A1is&text=%C4%84%C5%BEuolas%20ir%20%C4%97gl%C4%97",
        )
        .unwrap();
        assert_eq!(got.url, "https://lt.wikipedia.org/wiki/%C5%BDalgiris");
        assert_eq!(got.title, "Žalgirio mūšis");
        assert_eq!(got.text, "Ąžuolas ir ėglė");
    }

    #[test]
    fn the_first_of_repeated_keys_counts() {
        let got = clip(&link(&[
            ("url", "https://one.example"),
            ("title", "one"),
            ("url", "https://two.example"),
            ("title", "two"),
        ]))
        .unwrap();
        assert_eq!(
            (got.url.as_str(), got.title.as_str()),
            ("https://one.example/", "one")
        );
        let bad_first = link(&[("url", "file:///C:/a"), ("url", "https://two.example")]);
        assert_eq!(clip(&bad_first), None);
    }

    #[test]
    fn the_newest_clip_waits_and_is_taken_once() {
        let pending = PendingClip::default();
        assert_eq!(pending.take(), None);
        pending.put(clip("foxnotes://clip?url=https%3A%2F%2Fone.example").unwrap());
        pending.put(clip("foxnotes://clip?url=https%3A%2F%2Ftwo.example").unwrap());
        assert_eq!(pending.take().unwrap().url, "https://two.example/");
        assert_eq!(pending.take(), None);
    }
}
