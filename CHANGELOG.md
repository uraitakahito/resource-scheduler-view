# 変えたこと

版ごとに、画面と、見せる先（resource-scheduler）の要る版と、動かし方（設定・image）が変わったかを書く。release の workflow は、tag の版の節（`## <版>`）が無いと何も出さない（`ci/check-release-version.sh`）。出す時に、下の「未公開」の節を `## <版>` にする。

## 未公開

- まだ無い。

## 0.1.0

初めの版。見方は 2 つ（時計の輪・時間の帯）。読むだけで、resource-scheduler には書かない。

- 骨を置く（AI-138）。画面を配る server（`/healthz`・画面の file・アクセス制御）と、CI・image・docs。
  - 動かし方: image `ghcr.io/uraitakahito/resource-scheduler-view`・container の名 `resource-scheduler-view`・口 `127.0.0.1:8825`。設定は `RESOURCE_SCHEDULER_VIEW_LISTEN` と、下の `RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL`。
- resource-scheduler を読む（AI-138）。見せる先の要る版は resource-scheduler 0.4.0（定義を取った版）。
  - server が、resource-scheduler の読む操作 8 つ（今の状態・線の値・割り当て・回・頼みの列・知らせ・自動の範囲・過ぎた分）を呼び、答えを memory に控える（割り当て・回・頼みの列・知らせ・自動の範囲・過ぎた分は 5 秒、線の値は 60 秒。今の状態は 15 秒ごとに読み、load の直近 60 分を持つ）。読むだけで、書かない。
  - `GET /api/board` を足す。読んだ物を、節ごとに、読めた中身か読めなかった訳で返す（resource-scheduler が止まっていても 200）。時刻は UNIX のミリ秒。回の folder・命令の全文・process の番号は運ばない。
  - 設定 `RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL`（resource-scheduler の API の聞く先。既定 `http://127.0.0.1:8812`。`http://<host>:<port>` の形だけで、形が違えば起きない）。container で動かす時は `-e RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL=http://resource-scheduler.box:8080` を足す。起きた時の記録の行に `upstream=<聞く先>` が増えた。
  - resource-scheduler の定義（Smithy）を release の tag から取って digest で固め、呼ぶ側の crate（`crates/resource-scheduler-client/`）を作る `ci/gen.sh` と、CI の job `model`（`ci/gen.sh --check`）。
- 画面の土台（AI-138）。`crates/screen` の WebAssembly が `/api/board` を 5 秒ごとに読み、上の帯（名・版・見方の tab・読んだ時刻）・絵の下地（load の光と、今の割り当ての四角。WebGL2）・横の字の一覧（今の様子・今の割り当て・先の割り当て・流れている回・頼みの列・知らせ・自動の割り当て・線の値）を出す。見方は `/`（時計の輪）と `/lanes`（時間の帯）で、見方ごとの絵はこれから足す。日本語と英語。
- 時計の輪（AI-138。`/`）。割り当てを時刻の位置の弧で描く（軽い割り当ては輪 1 本、重い割り当ては全ての輪。輪の本数と 1 周の長さは resource-scheduler の線の値から）。針が今、輪の外の点線が頼み、粒が流れている回、中心の光が 1 分の load（線の値で色と脈が替わる）。OS の「動きを減らす」設定なら動かさない。
- 時間の帯（AI-138。`/lanes`）。横が時刻の時間割で、割り当てを列の帯で描く（軽い割り当ては列 1 本、重い割り当ては全ての列。列の本数と見える幅は resource-scheduler の線の値から）。縦の線が今、列の下の点線が頼み、細い帯が回（終わった回は薄い）、下に load の点の並びと線の値の横線。画面の状態の欄に `data-lanes-*` が増えた。
- 画面を WebAssembly にして server に埋め込む仕組み（AI-138。`ci/build-web.sh`・`crates/server/build.rs`・CI の job `web` と `e2e`）。`/` と `/lanes` で同じ入口を配り、CSP は同じ源の script・通信と wasm だけを許す。
  - `/healthz` に欄 `web`（`built` か `placeholder`）、許しの文の道 `/licenses/<名>` を足す。image の `/licenses` は file 6 つ（`resource-scheduler-view-web.third-party.txt` が増えた）。動かし方（設定・container の名・口）は変わらない。
