//! The request's language: the web sends `Accept-Language` with every call, and `scope` keeps
//! it for the whole request so `tr!` (corvia_core::i18n) picks the text there.
use axum::{extract::Request, http::header, middleware::Next, response::Response};

pub use corvia_core::i18n::{lang, Lang, LANG};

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
}
