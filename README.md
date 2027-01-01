# resource-scheduler-view

CPU の割り当てのスケジューラー（[resource-scheduler](https://github.com/uraitakahito/resource-scheduler)）の今の様子を見せる画面。見方は、時計の輪・時間の帯・奥行きの道の 3 つです（奥行きの道は 0.1.0 の後に足しました）。画面は WebAssembly で、サーバーが binary に埋め込んで配り、サーバーが resource-scheduler を読んで `GET /api/board` で返します。既定では読むだけで、resource-scheduler へ書く操作 3 つを押す「手の卓」は、設定 `RESOURCE_SCHEDULER_VIEW_HANDS=on` で入れた時だけ在ります（0.1.0 の後に足しました）。

A screen that shows the current state of a CPU permit scheduler ([resource-scheduler](https://github.com/uraitakahito/resource-scheduler)). It has three views: a clock ring, time lanes, and a road ahead (the road was added after 0.1.0). The server reads resource-scheduler, serves `GET /api/board`, and ships the screen (WebAssembly) embedded in its binary. It is read-only by default; a "hands desk" that relays three write operations to resource-scheduler exists only when started with `RESOURCE_SCHEDULER_VIEW_HANDS=on` (added after 0.1.0).
