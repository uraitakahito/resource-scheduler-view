//! resource-scheduler-view の画面。WebAssembly にして、server が配る。
//!
//! 見方は path で替わる（[`state::View`]。`/` は時計の輪、`/lanes` は時間の帯、`/road` は奥行きの道）。どの見方にも、上の帯（名とバージョン・見方の tab・
//! 読んだ時刻）と、横の字の一覧（今の様子・今の割り当て・先の割り当て・流れている回・頼みの列・知らせ・自動の割り当て）を出す。
//! 一覧は HTML の字なので、絵（canvas）が無くても全ての数を読めて、選べて、ブラウザの検索で引ける。
//!
//! - [`list`]: 一覧の中身（`/api/board` の答えから、節と行の字を組む）。[`paint`]: GPU で描く物の一覧と色。
//! - [`state`]: 画面の状態（見方・読みの頼みと答え・`data-` の欄）。[`words`]: 字（日本語と英語の小さな表）。
//! - wasm の時だけ: `web`（ブラウザの入口 `start`・fetch・出来事・履歴）・`page`（HTML の字）・`gl`（WebGL2）。
//!
//! 見方ごとの絵: [`ring`]（時計の輪）・[`lanes`]（時間の帯）・[`road`]（奥行きの道）。
#[cfg(target_arch = "wasm32")]
mod gl;
pub mod hands;
pub mod lanes;
pub mod list;
#[cfg(target_arch = "wasm32")]
mod page;
pub mod paint;
pub mod ring;
pub mod road;
pub mod state;
#[cfg(target_arch = "wasm32")]
mod web;
pub mod words;
