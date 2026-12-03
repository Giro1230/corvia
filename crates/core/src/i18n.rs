//! Messages in the reader's language: Korean, English or Japanese.
//! The server keeps the language of each request, and of each task (the language it was
//! created in) for what runs later: prompts, runner messages, failures. `LANG.scope` sets it,
//! `tr!` picks the text. Outside any scope it is Korean.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Ko,
    En,
    Ja,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Ko => "ko",
            Lang::En => "en",
            Lang::Ja => "ja",
        }
    }

    pub fn from_code(code: &str) -> Lang {
        match code {
            "en" => Lang::En,
            "ja" => Lang::Ja,
            _ => Lang::Ko,
        }
    }
}

tokio::task_local! {
    pub static LANG: Lang;
}

pub fn lang() -> Lang {
    LANG.try_with(|l| *l).unwrap_or_default()
}

/// `tr!("한국어 {x}", "English {x}", "日本語 {x}")` → a String in the current language.
/// Each text is a `format!` string, so `{name}` reads variables in scope.
#[macro_export]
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
    use super::{Lang, LANG};

    #[tokio::test]
    async fn scoped() {
        assert_eq!(tr!("가", "a", "あ"), "가");
        let n = 3;
        let s = LANG
            .scope(Lang::Ja, async { tr!("{n}개", "{n} items", "{n}個") })
            .await;
        assert_eq!(s, "3個");
        assert_eq!(Lang::from_code(Lang::En.code()), Lang::En);
    }
}
