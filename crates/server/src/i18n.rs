//! Messages in the reader's language: Korean, English or Japanese.
//! The web sends `Accept-Language` with every call; `scope` keeps it for the whole request, and
//! `tr!` picks the text there. Outside a request (runner messages, tests calling helpers directly)
//! it is Korean.
use axum::{extract::Request, http::header, middleware::Next, response::Response};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Ko,
    En,
    Ja,
}

tokio::task_local! {
    static LANG: Lang;
}

pub fn lang() -> Lang {
    LANG.try_with(|l| *l).unwrap_or(Lang::Ko)
}

/// The first supported language in `Accept-Language`; none at all keeps Korean, others get English.
pub fn parse(header: Option<&str>) -> Lang {
    let Some(h) = header.filter(|h| !h.trim().is_empty()) else {
        return Lang::Ko;
    };
    h.split(',')
        .map(|t| {
            t.split(';')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase()
        })
        .find_map(|t| match t.split('-').next() {
            Some("ko") => Some(Lang::Ko),
            Some("en") => Some(Lang::En),
            Some("ja") => Some(Lang::Ja),
            _ => None,
        })
        .unwrap_or(Lang::En)
}

pub async fn scope(req: Request, next: Next) -> Response {
    let l = parse(
        req.headers()
            .get(header::ACCEPT_LANGUAGE)
            .and_then(|v| v.to_str().ok()),
    );
    LANG.scope(l, next.run(req)).await
}

/// `tr!("한국어 {x}", "English {x}", "日本語 {x}")` → a String in the request's language.
/// Each text is a `format!` string, so `{name}` reads variables in scope.
macro_rules! tr {
    ($ko:literal, $en:literal, $ja:literal $(,)?) => {
        match $crate::i18n::lang() {
            $crate::i18n::Lang::Ko => format!($ko),
            $crate::i18n::Lang::En => format!($en),
            $crate::i18n::Lang::Ja => format!($ja),
        }
    };
}

#[cfg(test)]
mod tests {
    use super::{parse, Lang};

    #[test]
    fn picks_the_first_supported() {
        assert_eq!(parse(None), Lang::Ko);
        assert_eq!(parse(Some("ja")), Lang::Ja);
        assert_eq!(parse(Some("en-US,en;q=0.9")), Lang::En);
        assert_eq!(parse(Some("fr-FR,ja;q=0.8")), Lang::Ja);
        assert_eq!(parse(Some("de")), Lang::En);
    }

    #[tokio::test]
    async fn scoped_per_request() {
        assert_eq!(tr!("가", "a", "あ"), "가");
        let n = 3;
        let s = super::LANG
            .scope(Lang::Ja, async { tr!("{n}개", "{n} items", "{n}個") })
            .await;
        assert_eq!(s, "3個");
    }
}
