# resource-scheduler-view

CPU の割り当てのスケジューラー（[resource-scheduler](https://github.com/uraitakahito/resource-scheduler)）の今の様子を見せる画面。見方は、時計の輪と時間の帯の 2 つです（奥行きの道は、次の版で足します）。画面は WebAssembly で、サーバーが binary に埋め込んで配り、サーバーが resource-scheduler を読んで `GET /api/board` で返します。

A screen that shows the current state of a CPU permit scheduler ([resource-scheduler](https://github.com/uraitakahito/resource-scheduler)). It has two views, a clock ring and time lanes (a third, a road in depth, comes in the next version). The server reads resource-scheduler, serves `GET /api/board`, and ships the screen (WebAssembly) embedded in its binary.
