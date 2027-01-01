# resource-scheduler-view

CPU の割り当てのスケジューラー（[resource-scheduler](https://github.com/uraitakahito/resource-scheduler)）の今の様子を見せる画面。見方は、時計の輪・時間の帯・奥行きの道の 3 つです（奥行きの道は 0.1.0 の後に足しました）。画面は WebAssembly で、サーバーが binary に埋め込んで配り、サーバーが resource-scheduler を読んで `GET /api/board` で返します。

A screen that shows the current state of a CPU permit scheduler ([resource-scheduler](https://github.com/uraitakahito/resource-scheduler)). It has three views: a clock ring, time lanes, and a road ahead (the road was added after 0.1.0). The server reads resource-scheduler, serves `GET /api/board`, and ships the screen (WebAssembly) embedded in its binary.
