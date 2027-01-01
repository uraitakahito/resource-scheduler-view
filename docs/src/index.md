# はじめに

resource-scheduler-view は、CPU の割り当てのスケジューラー（[resource-scheduler](https://github.com/uraitakahito/resource-scheduler)）の今の様子を見せる画面。データは resource-scheduler の API から読むだけにする。

作っている途中で、今は骨の段。在るのは、サーバー（`resource-scheduler-view-server`）のアクセス制御・`/healthz`・「作っている途中」と書いた代わりの画面だけで、resource-scheduler はまだ読まない。見方は 3 つ（時計の輪・時間の帯・奥行きの道）を、段ごとに順に足す（[画面](screen.md)）。起こし方は [動かす](run.md)、版の出し方は [release を出す](release.md)、作り方は [開発](development.md) にある。

- サーバーは、代わりの画面の file を配り、`/healthz` に答える（[画面が読む API](api.md)）。既定では `127.0.0.1` で待ち受け、host の中からだけ届く。
- これから足す物: resource-scheduler を読む所と、それを画面の形にして返す `/api/…`。画面は、同じ源の `/api/…` だけを読む。resource-scheduler には読むだけで、書かない。
- これから足す画面は、描く所を WebGL2、字と押す物を HTML にする。
- データは持たない。鍵も token も持たない。
- 版は `0.1.0` で、tag はまだ打っていない（release はまだ出していない）。
- license は MIT。
