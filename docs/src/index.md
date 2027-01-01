# はじめに

resource-scheduler-view は、CPU の割り当てのスケジューラー（[resource-scheduler](https://github.com/uraitakahito/resource-scheduler)）の今の様子を見せる画面。データは resource-scheduler の API から読む。既定では読むだけで、書く操作（自動の入り切り・自動の範囲・知らせの受け取りの 3 つ）を押す「手の卓」は、設定で入れた時だけ在る。

版 0.1.0 に在るのは、サーバー（`resource-scheduler-view-server`）のアクセス制御・`/healthz`・resource-scheduler の読みと控え・それを画面の形にして返す `/api/board`・それを読む画面（WebAssembly。上の帯・時計の輪と時間の帯の絵・横の字の一覧）。見方は、時計の輪と時間の帯の 2 つ（[画面](screen.md)）。3 つ目の見方の奥行きの道（`/road`）は、その後に足した（次の版に入る）。起こし方は [動かす](run.md)、版の出し方は [release を出す](release.md)、作り方は [開発](development.md) にある。

- サーバーは、画面の file を配り、`/healthz` と `/api/board` に答える（[画面が読む API](api.md)）。既定では `127.0.0.1` で待ち受け、host の中からだけ届く。
- サーバーは、resource-scheduler の読む操作 8 つを呼び、答えを短く控えて（5 秒・60 秒・15 秒）、`/api/board` で節ごとに返す。resource-scheduler の一部が読めなくても、読めた節は返す。resource-scheduler には、既定では読むだけで、書かない（手の卓を入れた時だけ、書く操作 3 つを呼ぶ。[動かす](run.md) の「手の卓」）。聞く先は設定 `RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL`（[動かす](run.md)）。
- 画面は、同じ源の `/api/board` だけを、開いた時と 5 秒ごとに読む。
- 画面は、描く所を WebGL2、字と押す物を HTML にする（字を選べて、ブラウザの検索で引ける）。絵に出す数は、全て横の一覧にも字で出す。日本語と英語（ブラウザの言葉で決まる）。
- データは持たない（読んだ答えと load の直近 60 分を、memory に控えるだけ。disk には書かない）。鍵も token も持たない。
- 版は `0.1.0` で、tag はまだ打っていない（release はまだ出していない）。
- license は MIT。
