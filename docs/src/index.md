# はじめに

resource-scheduler-view は、CPU の割り当てのスケジューラー（[resource-scheduler](https://github.com/uraitakahito/resource-scheduler)）の今の様子を見せる画面。データは resource-scheduler の API から読むだけにする。

作っている途中で、今は読みの段。在るのは、サーバー（`resource-scheduler-view-server`）のアクセス制御・`/healthz`・resource-scheduler の読みと控え・それを画面の形にして返す `/api/board`・「作っている途中」と書いた代わりの画面。画面は、まだ `/api/board` を読まない（何のデータも出さない）。見方は 3 つ（時計の輪・時間の帯・奥行きの道）を、段ごとに順に足す（[画面](screen.md)）。起こし方は [動かす](run.md)、版の出し方は [release を出す](release.md)、作り方は [開発](development.md) にある。

- サーバーは、代わりの画面の file を配り、`/healthz` と `/api/board` に答える（[画面が読む API](api.md)）。既定では `127.0.0.1` で待ち受け、host の中からだけ届く。
- サーバーは、resource-scheduler の読む操作 8 つを呼び、答えを短く控えて（5 秒・60 秒・15 秒）、`/api/board` で節ごとに返す。resource-scheduler の一部が読めなくても、読めた節は返す。resource-scheduler には読むだけで、書かない。聞く先は設定 `RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL`（[動かす](run.md)）。
- これから足す物: `/api/board` を読む画面。画面は、同じ源の `/api/board` だけを読む。
- これから足す画面は、描く所を WebGL2、字と押す物を HTML にする。
- データは持たない（読んだ答えと load の直近 60 分を、memory に控えるだけ。disk には書かない）。鍵も token も持たない。
- 版は `0.1.0` で、tag はまだ打っていない（release はまだ出していない）。
- license は MIT。
