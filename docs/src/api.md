# 画面が読む API

在る道は、画面が読む `/api/board`（resource-scheduler の今の様子を、server が読んで控え、画面の形にして返す道）と、`/healthz` と、画面の file と、画面と一緒に配る物の許しの文（`/licenses/`）。

resource-scheduler には server が聞く。画面は、ブラウザから同じ源の `/api/board` だけを読む（CSP の `connect-src 'self'`）。既定では、どの道も `GET`（と `HEAD`）だけで、アクセス制御の層（下の節）を通る。書く道は、手の卓を入れて起こした時だけ 3 つ在る（下の「手の卓」）。

| 道 | 中身 |
|---|---|
| `GET /api/board` | resource-scheduler の今の様子（今の状態・load・線の値・割り当て・回・頼みの列・知らせ・自動の範囲・過ぎた分）。下の節 |
| `GET /healthz` | resource-scheduler-view 自身が生きているか（バージョン・今の時刻・埋め込んだ画面の種類・手の卓の入り切り `hands`（`on`・`off`））。resource-scheduler には聞かない |
| `PUT /api/hands/auto`・`PUT /api/hands/scope`・`POST /api/hands/notices/<番号>/take` | 手の卓（resource-scheduler へ書く 3 つの操作の中継）。**既定では無い**。下の「手の卓」 |
| `GET /`・`GET /lanes`・`GET /road` | 画面の入口の HTML（どれも同じ物。[画面](screen.md)） |
| `GET /app.css`・`GET /boot.js` | その style と、画面を起こす script |
| `GET /screen.js`・`GET /screen_bg.wasm` | 画面（WebAssembly）と、それを読む JavaScript |
| `GET /favicon.svg` | tab の印 |
| `GET /licenses/<名>` | 画面と一緒に配る物の許しの文 |

- ここに無い道は 404（`/index.html`・`/healthz/` も）。アクセス制御は、無い道の前でも効く。
- `HEAD` は、`GET` と同じ状態と header で、本文だけが無い。
- `Accept-Encoding: gzip` の付いた問いには、道の答え（`/api/board`・`/healthz` の JSON と画面の file）を gzip で返す。アクセス制御の層が断る答えは縮めない。
- どの答えにも（断る答えにも）、`X-Content-Type-Options: nosniff` と `Referrer-Policy: no-referrer` を付ける。

## `GET /api/board`

resource-scheduler の読む操作 8 つ（`GetState`・`GetLines`・`ListPermits`・`ListRuns`・`ListAsks`・`ListNotices`・`GetScope`・`ListHistory`）の答えを、1 つの答えに組んで返す。引数は無い（URL の引数は読まない）。型は `application/json`。

- **節ごとに、読めた中身か訳を持つ**: resource-scheduler の一部（か全て）が読めなくても、状態は 200 で、読めた節はそのまま出す。読めなかった節は、訳を持つ（下の「節の形」）。resource-scheduler が止まっていても 200 で、全ての節が訳を持つ。
- **時刻は全て UNIX のミリ秒**。
- **運ばない物**: 回の folder・命令の全文・process の番号は、答えに入れない（運ぶのは、命令の形 `shape` まで）。
- **決まった字はそのまま運ぶ**: 種・流し方・状態などの字は、resource-scheduler の字のまま（`cargo`・`permit`・`waiting` など）。resource-scheduler が後から足した字も、落とさずに運ぶ。
- **無い欄は書かない**: 下の表で「在れば」と書いた欄は、値が無ければ欄ごと無い。
- 読むだけの道。`POST` などの書く method は、アクセス制御の層が 405 で断る（`Origin` が付いていれば 403。下の「アクセス制御」）。
- 欄 `hands`（真偽）は、server が手の卓を入れて起きているか。画面は、真の時だけ押す物を出す。

### 答え

作り物のデータの例（割り当て 1 つ・その内の回 1 つ。頼みの列・知らせ・過ぎた分は空で、線の値は resource-scheduler がまだ受けていない時）。

```json
{
  "asOf": 1798797785000,
  "state": {
    "state": "ready",
    "data": {
      "at": 1798797780000,
      "usable": true,
      "load1": 3.5,
      "cores": 10,
      "usedCores": 2.5,
      "memoryPressure": 1,
      "sources": [
        {"name": "host", "status": "fresh", "seconds": 12},
        {"name": "process", "status": "missing"}
      ],
      "containers": [{"name": "example.box", "cores": 0.5}],
      "processes": [{"name": "example-process", "cores": 1.25}]
    }
  },
  "load": [
    {"at": 1798797770000, "load1": 3.25},
    {"at": 1798797785000, "load1": 3.5}
  ],
  "lines": {"state": "failed", "data": {"key": "lines-not-set"}},
  "permits": {
    "state": "ready",
    "data": [
      {
        "id": 7,
        "key": "member-a",
        "project": "example",
        "what": "見本の試験",
        "from": 1798797600000,
        "until": 1798798500000,
        "light": true,
        "raw": false,
        "holdsPushes": false,
        "kinds": ["cargo"],
        "runs": 3
      }
    ]
  },
  "runs": {
    "state": "ready",
    "data": [
      {
        "id": "run-0000-0001",
        "key": "member-a",
        "project": "example",
        "kind": "cargo",
        "mode": "permit",
        "at": 1798797660000,
        "permit": 7,
        "permitFrom": 1798797600000,
        "light": true,
        "shape": "cargo test --locked",
        "load1": 3.5,
        "idle": false,
        "stuck": false,
        "beat": 1798797690000
      }
    ]
  },
  "asks": {"state": "ready", "data": []},
  "notices": {"state": "ready", "data": []},
  "auto": {
    "state": "ready",
    "data": {
      "on": true,
      "kinds": ["cargo", "vitest"],
      "maxMinutes": 20,
      "maxRuns": 8,
      "maxPer30": 8,
      "loadBelow": 20,
      "pollSeconds": 30,
      "keeperWaitMinutes": 30
    }
  },
  "past": {
    "state": "ready",
    "data": {"from": 1798795985000, "until": 1798797785000, "permits": [], "runs": []}
  }
}
```

| 欄 | 形 | 中身 | 読む操作 |
|---|---|---|---|
| `asOf` | 時刻 | 答えを組んだ時刻（resource-scheduler-view の時計） | — |
| `state` | 節 | 今の状態（load・コア・計測の新しさ）。いちばん新しく読んだ物 | `GetState` |
| `load` | 並び（節でない） | 1 分の load の、直近 60 分の点（古い順。`at` は読んだ時刻で resource-scheduler-view の時計、`load1` は値）。読めなかった回と、load の無かった回の点は無い | `GetState` を読むたびに 1 点 |
| `lines` | 節 | 線の値（割り当てと回を判じる数） | `GetLines` |
| `permits` | 節（並び） | 空けていない割り当て（resource-scheduler の並びのまま） | `ListPermits` |
| `runs` | 節（並び） | 流れている回 | `ListRuns` |
| `asks` | 節（並び） | 頼みの列 | `ListAsks` |
| `notices` | 節（並び） | 知らせ | `ListNotices` |
| `auto` | 節 | 自動の割り当ての入り切り（`on`）と、その範囲 | `GetScope` |
| `past` | 節 | 過ぎた分（直近 30 分の窓に掛かる割り当てと回。空けた割り当て・消した割り当て・終わった回を含む） | `ListHistory` |

### 節の形

節は、読めた時と読めなかった時で、同じ 2 つの欄（`state` と `data`）を持つ。

```json
{"state": "ready", "data": []}
```

```json
{"state": "failed", "data": {"key": "upstream-returned", "values": {"status": 503}}}
```

- `ready` の `data` は、その節の中身（下の「節の中身」）。
- `failed` の `data` は、読めなかった訳。訳の鍵（`key`）と、差し込む値（`values`。無ければ欄ごと無い）で、人に見せる字は server が組まない（画面が、選んだ言語で組む）。

| 訳の鍵 | わけ | 値 |
|---|---|---|
| `upstream-unreachable` | resource-scheduler につながらない | — |
| `upstream-slow` | 4 秒（操作 1 つごと。つなぐ・送る・答えを読み終えるまで）で答えが揃わない | — |
| `upstream-returned` | 2xx でない状態が返った | `status`（HTTP の状態の数） |
| `upstream-unreadable` | 答えを読めない（JSON の形が違う・要る欄が無い・Key や id が空・時刻が入らないか 0・数が負。線の値では、`maxMinutes`・`lightMax`・`loadLimit` が 0 の時も） | — |
| `lines-not-set` | resource-scheduler が、線の値をまだ受けていない（`lines` の節だけ） | — |

- 訳には、聞く先の URL と、resource-scheduler の誤りの字を入れない。詳しい字（聞く先・操作の名・誤り）は、server の記録（stdout）に 1 行残る（答えの本文の字は、記録にも出さない）。
- 並びの節は、1 つでも読めない物が在れば、節ごと `failed`（途中までの並びは返さない）。

### 控える長さ

server は、読んだ答えを memory に控え、控えが新しい間は resource-scheduler に聞き直さない。

| 節 | 控える長さ | 読む時 |
|---|---|---|
| `permits`・`runs`・`asks`・`notices`・`auto`・`past` | 5 秒（6 つを一緒に読み直す） | `/api/board` が読まれた時に、控えが古ければ |
| `lines` | 60 秒 | 同じ |
| `state`（と `load` の点） | 15 秒 | `/api/board` が読まれていなくても、15 秒ごとに読む |

- 聞けなかった答え（訳）も、同じ長さ控える（止まっている resource-scheduler に、聞き続けない）。
- `load` は、resource-scheduler が過去の値を持たないので、server が 15 秒ごとの値を貯める。持つのは直近 60 分で、memory の中だけ（server を止めれば消え、起こした直後は点が少ない）。
- `past` の窓は、読み直した時刻から前の 30 分（`from` と `until` に出る）。窓より前に始まり、窓の中で終わった回も入る（resource-scheduler には 2 時間前から聞き、窓に掛かる物に絞る）。窓より前に空いた割り当て・終わった回は入らない。
- resource-scheduler には、`Host: 127.0.0.1` を付け、`Origin` を付けずに聞く。待つのは操作 1 つごとに 4 秒までで、送り直さない。

### 節の中身

どの表も、「在れば」と書いた欄のほかは、いつも在る。

`state`（今の状態）:

| 欄 | 中身 |
|---|---|
| `at` | resource-scheduler が、値の新しさを見た時刻 |
| `usable` | 判じに使ってよいか（出どころが全て新しく、値が全て在る） |
| `load1` | 1 分の load average（在れば） |
| `cores` | コアの数（在れば） |
| `usedCores` | 使っているコアの数（1 分の平均。在れば） |
| `memoryPressure` | memory pressure の段（在れば） |
| `sources` | 値の出どころごとの新しさ。`name`（`host`・`container`・`pressure`・`process`）・`status`（`fresh`・`stale`・`future`・`missing`）・`seconds`（取れてからの秒。`future` なら、先に進んでいる秒。在れば） |
| `containers`・`processes` | container の名ごと・process の名ごとの、使っているコアの数（`name` と `cores`。多い順） |
| `metricsError` | 計測に聞けなかった訳の鍵（`unreachable`・`timeout`・`returned`・`unreadable`。在れば） |

`lines`（線の値。どれも数）:

| 欄 | 中身 |
|---|---|
| `maxMinutes` | 1 つの割り当ての長さの上限（分） |
| `maxAheadHours` | 先の割り当てを置ける長さ（時間） |
| `loadLimit` | これ以上の load では割り当てない・始めない |
| `shortSeconds`・`shortWindowMinutes`・`shortCount`・`shortLoad` | 短い物の長さの上限（秒）・数える窓（分）・窓の内の数の上限・これ以上の load では流さない線 |
| `handLimit` | 手で流す同じ種の本数の上限 |
| `runningMaxMinutes` | 終わりの知らせの無い回を、流れていると読む長さの上限（分） |
| `lightMax`・`lightLoad`・`lightStopLoad`・`lightRunSeconds` | 軽い割り当ての、重ねてよい数・重ねる時の load の線・重なる回を止める load の線・内の回の長さの上限（秒） |
| `maxRuns`・`per30Minutes` | 割り当ての内の回数の上限と、回数を数える窓（分） |
| `blenderRunSeconds` | Blender の回の長さの上限（秒） |

`permits` の 1 つ（CPU の割り当て。`past.permits` も同じ形）:

| 欄 | 中身 |
|---|---|
| `id` | resource-scheduler が付けた番号（`past.permits` には無い） |
| `key`・`project`・`what` | 割り当てを受けるメンバーの Key・project・何を流すか |
| `from`・`until` | 始まりと終わりの時刻 |
| `light`・`raw`・`holdsPushes` | 軽い割り当てか・素で打つ印・push を待たせる印 |
| `kinds` | 種（空なら、種を絞らない） |
| `runs`・`per30` | 割り当ての内の回数の上限・30 分の内の回数の上限（在れば） |
| `heldUntil` | 終わりの後も、流れている回が在るので空けない時刻（在れば。`past.permits` には無い） |
| `removed`・`removedHow` | 消した時刻と、消した訳の字（在れば。`past.permits` だけ） |

`runs` の 1 つ（回。CPU 負荷の高い命令 1 度の流し。`past.runs` も同じ形）:

| 欄 | 中身 |
|---|---|
| `id`・`key`・`project` | 回の id・メンバーの Key・project |
| `role` | 役（在れば） |
| `kind`・`mode` | 種の字（`cargo`・`vitest` など）と、流し方（`permit`・`short`・`raw`・`push`） |
| `at` | 始めた時刻 |
| `permit`・`permitFrom` | 割り当ての内の回なら、その割り当ての番号と始まり（在れば。`past.runs` には `permit` が無く、Key と `permitFrom` で割り当てを名指す） |
| `light` | 軽い割り当ての内の回か |
| `shape` | 命令の形 |
| `load1` | 流す前の 1 分の load（`past.runs` で記録に無ければ 0） |
| `idle`・`stuck` | 組み終えて binary を流しているだけの回か・止めきれなかった process がまだ居るか |
| `beat` | いちばん新しい心拍の時刻（在れば） |
| `unknown` | 心拍が切れて、流れているか分からないと見られた時刻（在れば。`past.runs` には無い） |
| `ended`・`endedHow`・`seconds`・`status`・`stopped` | 終わった時刻・終わり方の字（`end`・`gone`）・長さ（秒）・終了コード・命令が止めた訳（どれも、在れば） |

`asks` の 1 つ（頼み）:

| 欄 | 中身 |
|---|---|
| `id`・`key`・`project`・`what` | 頼みの id・メンバーの Key・project・何を流すか |
| `minutes` | 頼んだ長さ（分） |
| `light` | 軽い割り当てで流せる形か |
| `kinds` | 種 |
| `runs`・`per30` | 回数の上限（在れば） |
| `state` | 状態（`waiting`・`placed`・`withdrawn`・`expired`） |
| `keeper` | 環境の受け持ちの判じを待っているか |
| `hold` | 自動では今割り当てない訳の字（在れば） |
| `outside` | 範囲の外になる訳の字の並び（無ければ空） |
| `load1`・`judgedAt` | 最後の判じに使った 1 分の load と、その時刻（在れば） |
| `askedAt`・`seenAt` | 頼んだ時刻と、最後に聞きに来た時刻 |
| `permitId` | 置いた割り当ての番号（在れば） |
| `auto` | 自動で置いたか |

`notices` の 1 つ（知らせ。環境の受け持ちに見てほしい出来事）:

| 欄 | 中身 |
|---|---|
| `id` | 番号 |
| `kind` | 種類の字（`runOverCap`・`askExpired`・`runUnknown`） |
| `at` | 控えた時刻 |
| `key` | 関わるメンバーの Key（在れば） |
| `run`・`permit`・`ask` | 関わる回の id・割り当ての番号・頼みの id（在れば） |

`auto`（自動の割り当て）:

| 欄 | 中身 |
|---|---|
| `on` | 効かせているか |
| `kinds` | 自動で割り当ててよい種 |
| `maxMinutes`・`maxRuns`・`maxPer30` | 自動で割り当てる長さ（分）・回数・30 分の内の回数の上限 |
| `loadBelow` | 割り当てる時の load の線（これ以上なら割り当てない） |
| `pollSeconds` | 頼んだ側が聞き直しに来る間隔の上限（秒） |
| `keeperWaitMinutes` | 環境の受け持ちの判じを待つ頼みを、列に残す長さ（分） |

`past`（過ぎた分）:

| 欄 | 中身 |
|---|---|
| `from`・`until` | 読んだ窓の始まりと終わり（30 分） |
| `permits` | 窓に掛かる割り当て（上の `permits` の形） |
| `runs` | 窓に掛かる回（上の `runs` の形） |

## `GET /healthz`

```json
{"hands":"off","now":"2027-01-01T00:00:00Z","status":"ok","version":"0.2.0","web":"built"}
```

- 欄は 5 つだけ。`hands` は手の卓の入り切り（`on`・`off`。設定で入れなければ `off`）、`status` はいつも `ok`、`version` は起きているバージョン、`now` は答えた時刻（UTC。RFC 3339）。
- `web` は、埋め込んだ画面の種類。`built` なら build した画面、`placeholder` なら代わりの物（画面を build せずに作った server。開くと、画面を起こせない訳が出る）。release の image は、いつも `built`。
- 型は `application/json`。
- 見るのは resource-scheduler-view 自身だけ。resource-scheduler が止まっていても `ok` を返す。

## 画面の file

どれも、server の binary に埋め込んだ file を返す。

| 道 | 型 |
|---|---|
| `/`・`/lanes`・`/road` | `text/html; charset=utf-8` |
| `/app.css` | `text/css; charset=utf-8` |
| `/boot.js`・`/screen.js` | `text/javascript; charset=utf-8` |
| `/screen_bg.wasm` | `application/wasm` |
| `/favicon.svg` | `image/svg+xml` |

- どれも `Cache-Control: no-cache` と `ETag`（中身の SHA-256 の頭の 8 byte を 16 進にして `"` で囲んだ字）を付ける。`If-None-Match` が合えば、本文の無い 304 を返す（弱い印 `W/` は外して比べ、`*` はどれにも合う）。ブラウザは毎回確かめ、変わっていなければ本文を取り直さない。
- HTML の答えには、次の CSP を付ける。script・style・画像・通信は、同じ源の物だけを許す。`'wasm-unsafe-eval'` は、WebAssembly を組んで動かすことだけの許しで、JavaScript の `eval` と、inline の script・`<style>`・`style` 属性は許さない。

  ```text
  default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'
  ```

## `GET /licenses/<名>`

画面と一緒にブラウザへ配る物の許しの文を、server の folder `/licenses`（image に入っている）から読んで返す。返すのは次の 2 つだけで、ほかの名は 404。image の外で動かす時（手元の `cargo run` など）は、file が無いので 404。

| 名 | 中身 | 型 |
|---|---|---|
| `resource-scheduler-view-web.third-party.txt` | 画面（wasm）に入る第三者の crate の一覧と、その許しの文 | `text/plain; charset=utf-8` |
| `rust-std-COPYRIGHT.html` | Rust の std とその依存の許しの文 | `text/html; charset=utf-8` |

- どちらも `Cache-Control: no-cache` を付ける（`ETag` は付けない）。
- `rust-std-COPYRIGHT.html` には、画面より狭い CSP を付ける（何も読ませない）。

  ```text
  default-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'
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
- 405 の答えには `Allow: GET, HEAD` を付ける。既定では書く道は無い（`/api/board` も読むだけ）。手の卓を入れた時の 3 つの道だけ、下の「手の卓」の条件が揃えば通す（欠ければ 403・`errors.hands`）。
- `Host`・`Origin`・method で断った要求は、記録（stdout）に 1 行残す（訳・method・道・`Host`・`Origin`）。問い合わせごとの行は出さない。

## 手の卓

resource-scheduler へ書く操作を、画面から押すための中継。**既定では無い**（設定 `RESOURCE_SCHEDULER_VIEW_HANDS=on` で起こした時だけ在る。[動かし方](run.md) の「手の卓」）。切の間は、下の 3 つの道も、ほかの書く要求と同じに断る（`Origin` が付いていれば 403、無ければ 405）。

| 道 | 本文（JSON） | resource-scheduler の操作 | 通った答え |
|---|---|---|---|
| `PUT /api/hands/auto` | `{"on": 真偽, "by": "名", "why": "訳"}` | `SetAuto`（自動の割り当てを止める・戻す） | `{}` |
| `PUT /api/hands/scope` | `{"scope": {"kinds": ["cargo"], "maxMinutes": 20, "maxRuns": 8, "maxPer30": 8, "loadBelow": 20, "pollSeconds": 30, "keeperWaitMinutes": 30}, "by": "名", "why": "訳"}` | `PutScope`（自動の範囲を置く） | `{}` |
| `POST /api/hands/notices/<番号>/take` | `{"by": "名", "why": "訳"}` | `TakeNotice`（知らせを受け取った事にする） | `{"taken": 真偽}`（もう受け取ってあった・無い番号なら偽） |

中継するのは、この 3 つだけ。割り当てを置く・消す、線の値を替える、手の道へ切り替えるなどの操作は、入れても呼べない。

### 受ける条件

次の全てが揃った要求だけを受ける。1 つでも欠ければ 403（`errors.hands`）で、resource-scheduler には届かない。

| 条件 | 訳 |
|---|---|
| `Host` が `127.0.0.1`・`localhost`（アクセス制御と同じ） | host の外から届いた要求を断る |
| `Origin` が、自分の源（`http://<Host の値>`）と同じ | ほかの site の page からの要求を断る。ブラウザの外からの `Origin` の無い要求も断る |
| header `x-resource-scheduler-view: hands` | form と、header を足せない要求（ほかの site からは、事前の問い合わせ無しに付けられない）を断る |
| `Content-Type` が `application/json` | form の送り（`text/plain` など）を断る |

- 本文は、上の表の欄だけを受ける（知らない欄・型の違う値・JSON でない本文は 400・`hands-body`）。
- `by`（名）は 1〜40 字、`why`（訳）は 1〜200 字（前後の空白は除く。改行などの制御の字と、見えない字（行と段落の区切り・向きを替える字・幅の無い字）は受けない）。無ければ 400（`hands-name`・`hands-why`）。
- 範囲の数は 1〜100000 の整数（400・`hands-scope-number`）、種は 1〜8 個で、英小文字・数字・`-` の 1〜20 字（400・`hands-scope-kinds`）。値が線の内かは resource-scheduler が判じ、断りはそのまま返す（下）。

### 名と訳の行き先

- resource-scheduler には、名を `view:<名>` にして渡す（resource-scheduler の記録に、画面から押した事と名が残る）。訳は渡さない（resource-scheduler の操作に訳の欄が無い）。
- 訳は、resource-scheduler-view の記録（stdout）に残す。resource-scheduler を呼ぶ前に `hands pressed` の行（操作・名・訳・中身＝入り切りの向き・範囲の値・知らせの番号）、答えが返った後に `hands` の行（操作・名・結果＝`ok` か断りの状態）。`hands pressed` の行だけが在って結果の行が無ければ、答えを待つ間に切れた要求で、resource-scheduler では書けていることが在る。
- 読めなかった本文の字は、記録に写さない（決まった字と状態だけを出す）。
- **名は、押す人が自分で書く字**で、server は誰が書いたかを確かめない。

### 断りの形

手の卓の道が断る答えは、`{"reason": <訳>}`（型は `application/json`）。`reason` は、画面の字の表で引く鍵と値（`{"key": "hands-name", "values": {"n": 40}}` の形）か、resource-scheduler の断りの字そのまま。

| 状態 | いつ | `reason` |
|---|---|---|
| 400 | 本文・名・訳・範囲の形が違う（resource-scheduler に聞く前） | 鍵（`hands-body`・`hands-name`・`hands-why`・`hands-scope-number`・`hands-scope-kinds`） |
| resource-scheduler の状態（4xx） | resource-scheduler が断った（値が線の外・手の道の間 など） | resource-scheduler の断りの字そのまま |
| 502 | resource-scheduler に届かない・5xx を返した・答えを読めない | 鍵（`upstream-unreachable`・`upstream-returned` など。`/api/board` の節の訳と同じ） |

- 通った時は、server が割り当て・知らせ・自動の範囲の控えを古いと印す（次の `/api/board` が読み直すので、押した結果が 5 秒待たずに画面に出る）。
- 受ける条件で断った要求（403）は、ほかの断りと同じ形（下の「断る答えの形」）で、記録に 1 行残す。

## 断る答えの形

アクセス制御の層が断る答えは、header `X-Amzn-Errortype` に型の名を付け、本文を JSON の `{"message":…,"code":…,"values":{…}}` にする（型は `application/json`）。`message` は日本語の字、`code` はその字の鍵、`values` は差し込む値（無ければ空）。

```json
{"code":"errors.host","message":"Host は 127.0.0.1 か localhost だけを受ける","values":{}}
```

```json
{"code":"errors.tooLarge","message":"本文は 2 MiB まで","values":{"n":2}}
```

無い道の 404 は、この形でない（本文は空）。
