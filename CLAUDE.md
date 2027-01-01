# resource-scheduler-view

CPU の割り当てのスケジューラー（resource-scheduler）の今の様子を見せる画面。データは resource-scheduler の API から読む（resource-scheduler は別の Rust の server。Smithy の restJson1。手元では `http://127.0.0.1:8812`、container からは `http://resource-scheduler.box:8080`）。課題は AI-138。作りは local-issues-view を雛形に写した。

## 作り

- `crates/server`: 画面を配る server（package `resource-scheduler-view`・binary `resource-scheduler-view-server`）。アクセス制御（断る答えの形は `src/errors.rs`）・`/healthz`・代わりの画面の file（`web-src/`）。resource-scheduler を呼ぶ所と画面が読む道（`/api/board`）は、まだ無い。data も鍵も token も持たない。
- `crates/core`: server と画面の両方が使う物（今は名と版だけ）。HTTP・時計・file に触れない。wasm でも build できる物だけを置く。
- 設定は `RESOURCE_SCHEDULER_VIEW_LISTEN`（既定 `127.0.0.1:8825`）だけ。

## 3 つの見方と段

- 見方: 時計の輪（`/`。入口）・時間の帯（`/lanes`）・奥行きの道（`/road`。DevOps の手の卓を持つ）。3 つとも 1 つの wasm（`crates/screen`。wasm-bindgen と web-sys で WebGL2 を直に使い、shader は GLSL ES 3.00。egui・wgpu は使わない）で描き、字・一覧・押す物は canvas に重ねた HTML。データの取り方（`GET /api/board` 1 本）は 3 つで共有する。
- 段: 骨（今）→ 読み（Smithy の定義から呼ぶ側の crate・resource-scheduler の読みと控え・`/api/board`・作り物の上流）→ 土台（wasm の画面の骨・HTML の字の一覧・見方の tab・日本語と英語・`ci/build-web.sh`・e2e）→ 時計の輪 → 時間の帯 → v0.1.0（共有の `8825` に起こし、上の帯から link）→ 奥行きの道 → 手の卓（既定は切。設定 `RESOURCE_SCHEDULER_VIEW_HANDS=on` の時だけ、自動の入り切り・自動の範囲・知らせの受け取りの 3 つを中継する）→ v0.2.0。段ごとに、要る物（読む道・部品・試験）をその段で足す。先の段の物を先に置かない。
- 輪・列・道の本数と色の替わる線は、resource-scheduler の線の値（`GET /lines`）から描く。決め打ちにしない。
- 共有の resource-scheduler（`8812`）には、読むだけの要求（GET）だけを当てる。書く操作の試しは、作り物の上流か、手元の使い捨ての resource-scheduler で。

## 決まり

- push は `roster push`。worktree は `../resource-scheduler-view-worktrees/<branch の / を - に>` に置く。
- macOS の runner は使わない。
- action は commit の SHA で、image は digest で留める。image は Docker Hub でなく ECR Public か quay.io から取る（CI と release の元の image だけ、ECR Public が断った時と取り直しを使い切った時に、同じ digest を `mirror.gcr.io` から取る。`ci/pull-image.sh --build-args`）。
- 共有の環境（動かしている `resource-scheduler-view` の container）は、メンバーが勝手に起こす・止めない（`.claude/roles/config.jsonc` の `infra`）。手元で試す口は、TPM が分けた帯から取り、動かしている口（`8825`）と重ならない物にする。docs と `ci/smoke-image.sh` の既定の `18825` は例なので、手元では帯の口を `RESOURCE_SCHEDULER_VIEW_LISTEN`・`SMOKE_PORT` で渡す。
- 公開の repo。commit の文と PR の本文に session の link と『Generated with』の行を書かない。試験・docs・写しのデータは作り物だけ（メンバーの名は `member-a` など）。公開する写し（本・README・PR）は、作り物の上流に向けた画面から撮る。
- repo の字に、ほかの道具の名と、コンピューターを指す「機械」を書かない（`ci/check-wording.sh`。この file と `.claude/` は見ない）。全てを指す語は「全て」と書く。
