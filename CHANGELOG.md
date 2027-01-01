# 変えたこと

版ごとに、画面と、見せる先（resource-scheduler）の要る版と、動かし方（設定・image）が変わったかを書く。release の workflow は、tag の版の節（`## <版>`）が無いと何も出さない（`ci/check-release-version.sh`）。出す時に、下の「未公開」の節を `## <版>` にする。

## 未公開

- 骨を置く（AI-138）。画面を配る server（`/healthz`・代わりの画面の file・アクセス制御）と、CI・image・docs。
  - 画面は、作っている途中と書いた代わりの 1 枚（`/`）。見方（時計の輪・時間の帯・奥行きの道）は、これから足す。
  - 動かし方: image `ghcr.io/uraitakahito/resource-scheduler-view`・container の名 `resource-scheduler-view`・口 `127.0.0.1:8825`。設定は `RESOURCE_SCHEDULER_VIEW_LISTEN` と、下の `RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL`。
- resource-scheduler を読む（AI-138）。見せる先の要る版は resource-scheduler 0.4.0（定義を取った版）。
  - server が、resource-scheduler の読む操作 8 つ（今の状態・線の値・割り当て・回・頼みの列・知らせ・自動の範囲・過ぎた分）を呼び、答えを memory に控える（割り当て・回・頼みの列・知らせ・自動の範囲・過ぎた分は 5 秒、線の値は 60 秒。今の状態は 15 秒ごとに読み、load の直近 60 分を持つ）。読むだけで、書かない。
  - `GET /api/board` を足す。読んだ物を、節ごとに、読めた中身か読めなかった訳で返す（resource-scheduler が止まっていても 200）。時刻は UNIX のミリ秒。回の folder・命令の全文・process の番号は運ばない。
  - 設定 `RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL`（resource-scheduler の API の聞く先。既定 `http://127.0.0.1:8812`。`http://<host>:<port>` の形だけで、形が違えば起きない）。container で動かす時は `-e RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL=http://resource-scheduler.box:8080` を足す。起きた時の記録の行に `upstream=<聞く先>` が増えた。
  - resource-scheduler の定義（Smithy）を release の tag から取って digest で固め、呼ぶ側の crate（`crates/resource-scheduler-client/`）を作る `ci/gen.sh` と、CI の job `model`（`ci/gen.sh --check`）。
  - 画面は、まだ代わりの 1 枚のまま（`/api/board` を読む画面は、次の段で足す）。
