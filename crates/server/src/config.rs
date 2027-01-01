//! 設定（環境変数）。起きる時に 1 度読み、形が違えば起きない。
//!
//! | 名 | 中身 | 既定 |
//! |---|---|---|
//! | `RESOURCE_SCHEDULER_VIEW_LISTEN` | 待ち受ける所 | `127.0.0.1:8825` |
//! | `RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL` | resource-scheduler の API の聞く先。`http://<host>:<port>` の形 | `http://127.0.0.1:8812` |
//! | `RESOURCE_SCHEDULER_VIEW_HANDS` | 手の卓（resource-scheduler へ書く 3 つの操作）を入れるか。`on` か `off` | `off` |
//!
//! ここに無い名は読まない。空の値は、無いのと同じ。
//! 聞く先は、server だけが読む先（画面は読まず、CSP にも書かない）。

/// 待ち受ける所の既定。host の中からだけ届く所。
pub const DEFAULT_LISTEN: &str = "127.0.0.1:8825";

/// resource-scheduler の API の聞く先の既定。
pub const DEFAULT_UPSTREAM_URL: &str = "http://127.0.0.1:8812";

/// 読んだ設定。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// 待ち受ける所（`RESOURCE_SCHEDULER_VIEW_LISTEN`）。
    pub listen: String,
    /// resource-scheduler の API の聞く先（`RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL`）。
    pub upstream: Upstream,
    /// 手の卓を入れるか（`RESOURCE_SCHEDULER_VIEW_HANDS`。既定は切）。
    pub hands: bool,
}

/// 呼ぶ先の API の聞く先。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Upstream {
    /// つなぐ先（`<host>:<port>`）。
    pub authority: String,
}

impl Upstream {
    /// 聞く先の URL（記録に書く字）。
    pub fn url(&self) -> String {
        format!("http://{}", self.authority)
    }
}

impl Settings {
    /// 環境変数から読む。形が違えば、その訳。
    pub fn from_env() -> Result<Self, String> {
        Self::read(|name| std::env::var(name).ok())
    }

    /// 名から値を引く関数で読む（試験は環境変数を使わずに呼ぶ）。空の値は、無いのと同じ。
    pub fn read(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let get = |name: &str| get(name).filter(|v| !v.is_empty());
        let upstream = |name: &str, default: &str| {
            let url = get(name).unwrap_or_else(|| default.to_owned());
            let authority = parse_upstream(&url).ok_or_else(|| {
                format!(
                    "{name} は http://<host>:<port> の形で、host は英数字と . - だけ、port は 1〜65535（{url}）"
                )
            })?;
            Ok::<_, String>(Upstream { authority })
        };
        Ok(Self {
            listen: get("RESOURCE_SCHEDULER_VIEW_LISTEN")
                .unwrap_or_else(|| DEFAULT_LISTEN.to_owned()),
            upstream: upstream("RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL", DEFAULT_UPSTREAM_URL)?,
            hands: match get("RESOURCE_SCHEDULER_VIEW_HANDS").as_deref() {
                None | Some("off") => false,
                Some("on") => true,
                Some(other) => {
                    return Err(format!(
                        "RESOURCE_SCHEDULER_VIEW_HANDS は on か off（{other}）"
                    ));
                }
            },
        })
    }
}

/// 聞く先 `http://<host>:<port>` から、つなぐ先（`<host>:<port>`）を取り出す。後ろの `/` 1 つは受ける。
/// パス・`?`・`#`・利用者の名（`user@`）・`https://` は受けない。
fn parse_upstream(url: &str) -> Option<String> {
    let rest = url.strip_prefix("http://")?;
    let authority = rest.strip_suffix('/').unwrap_or(rest);
    host_port(authority).then(|| authority.to_owned())
}

/// `<host>:<port>` の形か（host は英数字と `.`・`-`、port は 1〜65535）。
fn host_port(authority: &str) -> bool {
    let Some((host, port)) = authority.rsplit_once(':') else {
        return false;
    };
    let host_ok = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'));
    let port_ok =
        port.bytes().all(|b| b.is_ascii_digit()) && port.parse::<u16>().is_ok_and(|p| p > 0);
    host_ok && port_ok
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(pairs: &[(&str, &str)]) -> Result<Settings, String> {
        Settings::read(|name| {
            pairs
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| (*v).to_owned())
        })
    }

    #[test]
    fn 何も書かなければ既定() {
        let settings = read(&[]).unwrap();
        assert_eq!(settings.listen, "127.0.0.1:8825");
        assert_eq!(settings.upstream.authority, "127.0.0.1:8812");
        assert_eq!(settings.upstream.url(), "http://127.0.0.1:8812");
        assert_eq!(DEFAULT_LISTEN, "127.0.0.1:8825");
        assert_eq!(DEFAULT_UPSTREAM_URL, "http://127.0.0.1:8812");
        assert!(!settings.hands);
    }

    #[test]
    fn 手の卓は_on_と書いた時だけ入り_ほかの字は断る() {
        let hands = |value: &str| read(&[("RESOURCE_SCHEDULER_VIEW_HANDS", value)]);
        assert!(hands("on").unwrap().hands);
        assert!(!hands("off").unwrap().hands);
        assert!(!hands("").unwrap().hands);
        for bad in ["ON", "true", "1", "yes", " on"] {
            assert_eq!(
                hands(bad).unwrap_err(),
                format!("RESOURCE_SCHEDULER_VIEW_HANDS は on か off（{bad}）")
            );
        }
    }

    #[test]
    fn 書いた値を使い_空の値は無いのと同じ() {
        let settings = read(&[
            ("RESOURCE_SCHEDULER_VIEW_LISTEN", "127.0.0.1:18825"),
            (
                "RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL",
                "http://resource-scheduler.box:8080",
            ),
        ])
        .unwrap();
        assert_eq!(settings.listen, "127.0.0.1:18825");
        assert_eq!(settings.upstream.authority, "resource-scheduler.box:8080");
        let empty = read(&[
            ("RESOURCE_SCHEDULER_VIEW_LISTEN", ""),
            ("RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL", ""),
        ])
        .unwrap();
        assert_eq!(empty, read(&[]).unwrap());
    }

    #[test]
    fn 聞く先の後ろの_slash_は_1_つだけ受ける() {
        let settings = read(&[(
            "RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL",
            "http://127.0.0.1:8812/",
        )])
        .unwrap();
        assert_eq!(settings.upstream.authority, "127.0.0.1:8812");
    }

    #[test]
    fn 聞く先の形が違えば_名と字を添えて断る() {
        let name = "RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL";
        for url in [
            "127.0.0.1:8812",
            "https://127.0.0.1:8812",
            "http://127.0.0.1",
            "http://127.0.0.1:",
            "http://:8812",
            "http://127.0.0.1:0",
            "http://127.0.0.1:65536",
            "http://127.0.0.1:+80",
            "http://127.0.0.1:8812//",
            "http://127.0.0.1:8812/api",
            "http://127.0.0.1:8812?x=1",
            "http://127.0.0.1:8812#x",
            "http://user@127.0.0.1:8812",
            "http://[::1]:8812",
            "http://a b:8812",
        ] {
            assert_eq!(
                read(&[(name, url)]).unwrap_err(),
                format!(
                    "{name} は http://<host>:<port> の形で、host は英数字と . - だけ、port は 1〜65535（{url}）"
                ),
                "{url}"
            );
        }
    }
}
