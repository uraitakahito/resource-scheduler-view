//! 設定（環境変数）。起きる時に 1 度読む。
//!
//! | 名 | 中身 | 既定 |
//! |---|---|---|
//! | `RESOURCE_SCHEDULER_VIEW_LISTEN` | 待ち受ける所 | `127.0.0.1:8825` |
//!
//! ここに無い名は読まない。空の値は、無いのと同じ。

/// 待ち受ける所の既定。host の中からだけ届く所。
pub const DEFAULT_LISTEN: &str = "127.0.0.1:8825";

/// 読んだ設定。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// 待ち受ける所（`RESOURCE_SCHEDULER_VIEW_LISTEN`）。
    pub listen: String,
}

impl Settings {
    /// 環境変数から読む。
    pub fn from_env() -> Self {
        Self::read(|name| std::env::var(name).ok())
    }

    /// 名から値を引く関数で読む（試験は環境変数を使わずに呼ぶ）。空の値は、無いのと同じ。
    pub fn read(get: impl Fn(&str) -> Option<String>) -> Self {
        let get = |name: &str| get(name).filter(|v| !v.is_empty());
        Self {
            listen: get("RESOURCE_SCHEDULER_VIEW_LISTEN")
                .unwrap_or_else(|| DEFAULT_LISTEN.to_owned()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(pairs: &[(&str, &str)]) -> Settings {
        Settings::read(|name| {
            pairs
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| (*v).to_owned())
        })
    }

    #[test]
    fn 何も書かなければ既定() {
        assert_eq!(read(&[]).listen, "127.0.0.1:8825");
        assert_eq!(DEFAULT_LISTEN, "127.0.0.1:8825");
    }

    #[test]
    fn 書いた値を使い_空の値は無いのと同じ() {
        let settings = read(&[("RESOURCE_SCHEDULER_VIEW_LISTEN", "127.0.0.1:18825")]);
        assert_eq!(settings.listen, "127.0.0.1:18825");
        assert_eq!(read(&[("RESOURCE_SCHEDULER_VIEW_LISTEN", "")]), read(&[]));
    }
}
