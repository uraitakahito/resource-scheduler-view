# 画面が読む API

今は骨の段で、在る道は `/healthz` と、代わりの画面の file だけ。画面が読む `/api/…`（resource-scheduler の今の様子を、server が読んで画面の形にして返す道）は、次の段で足す。

どの道も `GET`（と `HEAD`）だけで、アクセス制御の層（下の節）を通る。

| 道 | 中身 |
|---|---|
| `GET /healthz` | resource-scheduler-view 自身が生きているか（版・今の時刻）。resource-scheduler には聞かない |
| `GET /` | 代わりの画面の HTML（[画面](screen.md)） |
| `GET /app.css` | その style |
| `GET /favicon.svg` | tab の印 |

- ここに無い道は 404（`/index.html`・`/healthz/` も）。アクセス制御は、無い道の前でも効く。
- `HEAD` は、`GET` と同じ状態と header で、本文だけが無い。
- `Accept-Encoding: gzip` の付いた問いには、道の答え（`/healthz` の JSON と画面の file）を gzip で返す。アクセス制御の層が断る答えは縮めない。
- どの答えにも（断る答えにも）、`X-Content-Type-Options: nosniff` と `Referrer-Policy: no-referrer` を付ける。

## `GET /healthz`

```json
{"now":"2027-01-01T00:00:00Z","status":"ok","version":"0.1.0"}
```

- 欄は 3 つだけ。`status` はいつも `ok`、`version` は起きている版、`now` は答えた時刻（UTC。RFC 3339）。
- 型は `application/json`。
- 見るのは resource-scheduler-view 自身だけ。resource-scheduler が止まっていても `ok` を返す。

## 代わりの画面の file

`/`・`/app.css`・`/favicon.svg` は、server の binary に埋め込んだ file を返す。

| 道 | 型 |
|---|---|
| `/` | `text/html; charset=utf-8` |
| `/app.css` | `text/css; charset=utf-8` |
| `/favicon.svg` | `image/svg+xml` |

- どれも `Cache-Control: no-cache` と `ETag`（中身の SHA-256 の頭の 8 byte を 16 進にして `"` で囲んだ字）を付ける。`If-None-Match` が合えば、本文の無い 304 を返す（弱い印 `W/` は外して比べ、`*` はどれにも合う）。ブラウザは毎回確かめ、変わっていなければ本文を取り直さない。
- HTML の答えには、次の CSP を付ける。script と通信は許さない（今の画面は script を持たず、どこにも聞かない）。

  ```text
  default-src 'none'; style-src 'self'; img-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'
  ```

## アクセス制御

host（resource-scheduler-view を動かす環境）の中からの、読む要求だけを受ける。どの道の前にも（無い道の前にも）掛かる。

| 断る時 | 状態 | 型 | `code` |
|---|---|---|---|
| `Host` が `127.0.0.1`・`localhost` でない（port は問わない） | 403 | `Forbidden` | `errors.host` |
| `GET`・`HEAD` のほかの要求に `Origin` が付いている | 403 | `Forbidden` | `errors.origin` |
| `GET`・`HEAD` のほかの要求（`Origin` が無い） | 405 | `MethodNotAllowed` | `errors.method` |
| 本文が 2 MiB を超える | 413 | `PayloadTooLarge` | `errors.tooLarge` |
| 本文を読めない（送り手が途中で切った、など） | 400 | `SerializationException` | `errors.unreadableBody` |
| 答えの頭までに 5 秒を超える | 503 | `Unavailable` | `errors.tooSlow.seconds` |

- 見る順は、`Host` → `Origin` と method → 時間切れ → 本文の上限。
- 405 の答えには `Allow: GET, HEAD` を付ける。書く道は無い。
- `Host`・`Origin`・method で断った要求は、記録（stdout）に 1 行残す（訳・method・道・`Host`・`Origin`）。問い合わせごとの行は出さない。

## 断る答えの形

アクセス制御の層が断る答えは、header `X-Amzn-Errortype` に型の名を付け、本文を JSON の `{"message":…,"code":…,"values":{…}}` にする（型は `application/json`）。`message` は日本語の字、`code` はその字の鍵、`values` は差し込む値（無ければ空）。

```json
{"code":"errors.host","message":"Host は 127.0.0.1 か localhost だけを受ける","values":{}}
```

```json
{"code":"errors.tooLarge","message":"本文は 2 MiB まで","values":{"n":2}}
```

無い道の 404 は、この形でない（本文は空）。
