# resource-scheduler-view

CPU の割り当てのスケジューラー（resource-scheduler）の今の様子を見せる画面。データは resource-scheduler の API から読む（resource-scheduler は別の Rust の server。Smithy の restJson1。手元では `http://127.0.0.1:8812`、container からは `http://resource-scheduler.box:8080`）。課題は AI-138。作りは local-issues-view を雛形に写した。

## 作り

- `crates/server`: 画面を配る server（package `resource-scheduler-view`・binary `resource-scheduler-view-server`）。アクセス制御（断る答えの形は `src/errors.rs`）・`/healthz`（`web` は `built` か `placeholder`）・画面の file（`src/web.rs`。入口は `web-src/`、wasm は `ci/build-web.sh` が置く `web/` を `build.rs` が埋め込み、無ければ代わりの物）・許しの文の `/licenses/`（`src/licenses.rs`）・resource-scheduler を呼ぶ所（`src/upstream.rs`・`src/upstream/resource_scheduler.rs`。読む操作 8 つと、手の卓を入れた時だけ呼ぶ書く操作 3 つ。`Host: 127.0.0.1` を付け、4 秒で切り、送り直さない）・画面が読む道 `/api/board`（`src/board.rs`。控えは 5 秒、線の値は 60 秒、今の状態は 15 秒ごとに読んで load の直近 60 分を memory に持つ。読めない節は訳を持ち、答えは 200）。試験の呼ぶ先は、作り物の上流（`tests/common/resource_scheduler.rs`）。手元で画面を試す時と写しを撮る時の作り物の上流は `e2e/stub.mjs`（`node e2e/stub.mjs`）。disk に書く data も鍵も token も持たない。
- `crates/core`: server と画面の両方が使う物（名とバージョン・画面に出す字＝訳の鍵と値の `text.rs`・節ごとの ready／failed の `section.rs`・`/api/board` の答えの型の `board.rs`）。HTTP・時計・file に触れない。wasm でも build できる物だけを置く。
- `crates/screen`: 画面（package `resource-scheduler-view-screen`）。`ci/build-web.sh` が WebAssembly にし、`crates/server/web/`（git の外）に `screen.js`・`screen_bg.wasm` を置く。その後に build した server が埋め込む（`crates/screen` を変えたら `ci/build-web.sh` から流し直す）。wasm-bindgen のバージョンを上げる時は、`ci/build-web.sh` の digest の表も足す。
- `e2e`: 画面のブラウザの試験（Playwright）。作り物の上流と、画面を埋め込んだ server を自分で起こす。
- `crates/resource-scheduler-client`: resource-scheduler を呼ぶ側の crate（package `resource_scheduler_client`）。`model/` の定義から `ci/gen.sh` が作った物で、手で直さない。workspace の member だが default-members の外（試験は `cargo test --locked -p resource_scheduler_client`）。
- `model/`: resource-scheduler の定義（`resource-scheduler/resource-scheduler.smithy`。release の tag から取り、`ci/gen.sh` の PINS の digest で固める。バージョンは `ci/upstream.env`）・`smithy-build.json`・`smithy-lock.json`。`ci/gen.sh` で取り直して作り直し、`--check` で確かめ（CI の job `model`）、`--lock` で jar の一覧を作り直す。上げ方は `docs/src/development.md` の「呼ぶ先のバージョンを上げる時」。
- 設定は 3 つ: `RESOURCE_SCHEDULER_VIEW_LISTEN`（既定 `127.0.0.1:8825`）と `RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL`（既定 `http://127.0.0.1:8812`。`http://<host>:<port>` の形だけで、形が違えば起きない）と `RESOURCE_SCHEDULER_VIEW_HANDS`（手の卓。既定 `off`。`on` の時だけ書く道 3 つが在る）。
- 手の卓: 道の名と本文の型と形の検めは `crates/core/src/hands.rs`（server と画面が同じ物を使う）、中継は `crates/server/src/hands.rs`、受ける条件は `crates/server/src/guard.rs`、画面の組み立ては `crates/screen/src/hands.rs`（欄は `page.rs`、送りは `web.rs`）。中継する操作を足す時は、守りと残る穴（`docs/src/run.md` の「手の卓」）を読み直してから。

## 3 つの見方と段

- 見方: 時計の輪（`/`。入口）・時間の帯（`/lanes`）・奥行きの道（`/road`）。手の卓（入れた時だけ）は、どの見方でも絵と一覧の下に出る。3 つとも 1 つの wasm（`crates/screen`。wasm-bindgen と web-sys で WebGL2 を直に使い、shader は GLSL ES 3.00。egui・wgpu は使わない）で描き、字・一覧・押す物は canvas に重ねた HTML。データの取り方（`GET /api/board` 1 本）は 3 つで共有する。
- 段: 骨 → 読み（Smithy の定義から呼ぶ側の crate・resource-scheduler の読みと控え・`/api/board`・作り物の上流）→ 土台（wasm の画面の骨・HTML の字の一覧・見方の tab・日本語と英語・`ci/build-web.sh`・e2e）→ 時計の輪（`crates/screen/src/ring.rs`）→ 時間の帯（`crates/screen/src/lanes.rs`）→ v0.1.0（共有の `8825` に起こし、上の帯から link）→ 奥行きの道（`crates/screen/src/road.rs`）→ 手の卓（既定は切。設定 `RESOURCE_SCHEDULER_VIEW_HANDS=on` の時だけ、自動の入り切り・自動の範囲・知らせの受け取りの 3 つを中継する）→ v0.2.0（今）。段ごとに、要る物（読む道・部品・試験）をその段で足す。先の段の物を先に置かない。
- 輪・列・道の本数と色の替わる線は、resource-scheduler の線の値（`GET /lines`）から描く。決め打ちにしない。
- 共有の resource-scheduler（`8812`）には、読むだけの要求（GET）だけを当てる。書く操作の試しは、作り物の上流か、手元の使い捨ての resource-scheduler で。

## 決まり

- push は `roster push`。worktree は `../resource-scheduler-view-worktrees/<branch の / を - に>` に置く。
- macOS の runner は使わない。
- action は commit の SHA で、image は digest で留める。image は Docker Hub でなく ECR Public か quay.io から取る（CI と release の元の image だけ、ECR Public が断った時と取り直しを使い切った時に、同じ digest を `mirror.gcr.io` から取る。`ci/pull-image.sh --build-args`）。
- 共有の環境（動かしている `resource-scheduler-view` の container）は、メンバーが勝手に起こす・止めない（`.claude/roles/config.jsonc` の `infra`）。手元で試す口は、TPM が分けた帯から取り、動かしている口（`8825`）と重ならない物にする。docs と `ci/smoke-image.sh` の既定の `18825` は例なので、手元では帯の口を `RESOURCE_SCHEDULER_VIEW_LISTEN`・`SMOKE_PORT` で渡す。
- 公開の repo。commit の文と PR の本文に session の link と『Generated with』の行を書かない。試験・docs・写しのデータは作り物だけ（メンバーの名は `member-a` など）。公開する写し（本・README・PR）は、作り物の上流に向けた画面から撮る。
- repo の字に、ほかの道具の名と、コンピューターを指す「機械」を書かない（`ci/check-wording.sh`。この file と `.claude/` は見ない）。全てを指す語は「全て」と書く。
