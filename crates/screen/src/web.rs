//! ブラウザの入口（wasm の時だけ）。JavaScript（`boot.js`）が [`start`] を呼ぶ。
//!
//! ここは薄い層:
//! - ブラウザの言葉（`navigator.language`）と path（`location.pathname`）を、状態（[`Screen`]）に渡す。戻る・進む（`popstate`）でも。
//! - `/api/board` を、開いた時と 5 秒ごとに、同じ源の fetch で読む（CSP の `connect-src 'self'`。待つのは 8 秒まで）。
//! - WebGL2 を使えないブラウザでも起きる（絵の代わりに訳を出し、字の一覧は出す）。
//! - 見方の tab を押したら、読み込み直さずに見方を替え、履歴に積む（`pushState`）。新しいタブで開く押し方は、ブラウザに任せる。
//! - 描き直す: HTML の字（`page.rs`）と、canvas の絵（`gl.rs`。窓の大きさが替わった時も）。
//! - 今の状態を、`document.body` の `data-` の欄に書く（`data-state`・`data-lang`・`data-view`・`data-canvas`・`data-board`・`data-permits`・
//!   `data-upcoming`・`data-runs`・`data-asks`・`data-notices`・`data-load`・`data-quads`。ブラウザの試験が読む）。
//!
//! 聞き手（Closure）は、page の続く間ずっと要るので、`forget` で持ち続ける。
use std::cell::RefCell;
use std::rc::Rc;

use resource_scheduler_view_core::board::API;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Element, HtmlCanvasElement, MouseEvent};

use crate::gl::Painter;
use crate::page::Page;
use crate::paint::{base, floats};
use crate::state::{FETCH_TIMEOUT_MS, Failure, REFRESH_MS, Screen, View};
use crate::words::Lang;

/// 画面とブラウザのつなぎ。
struct Shell {
    screen: Screen,
    page: Page,
    /// 絵の描き手。WebGL2 を使えなければ無い（字の一覧だけを出す）。
    painter: Option<Painter>,
    /// 描いた四角の数。
    quads: usize,
}

type Shared = Rc<RefCell<Shell>>;

/// 画面を起こす。
#[wasm_bindgen]
pub fn start() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let doc = window.document().ok_or("no document")?;
    let lang = Lang::from_browser(&window.navigator().language().unwrap_or_default());
    let canvas: HtmlCanvasElement = doc
        .get_element_by_id("screen")
        .ok_or("#screen が無い")?
        .dyn_into()?;
    // WebGL2 を使えなくても、画面は起こす（絵の代わりに訳を出し、字の一覧は出す）。
    let painter = Painter::new(canvas)
        .inspect_err(|error| {
            web_sys::console::warn_2(&JsValue::from_str("絵を描けない"), error);
        })
        .ok();
    let mut screen = Screen::new(lang, &path());
    screen.no_canvas = painter.is_none();
    let shell = Rc::new(RefCell::new(Shell {
        screen,
        page: Page::find(doc.clone())?,
        painter,
        quads: 0,
    }));
    render(&shell);
    reload(&shell);

    // 5 秒ごとに読み直す。
    let tick = Closure::<dyn FnMut()>::new({
        let shell = shell.clone();
        move || reload(&shell)
    });
    window.set_interval_with_callback_and_timeout_and_arguments_0(
        tick.as_ref().unchecked_ref(),
        REFRESH_MS,
    )?;
    tick.forget();

    // 戻る・進む。
    let popstate = Closure::<dyn FnMut()>::new({
        let shell = shell.clone();
        move || {
            shell.borrow_mut().screen.moved(&path());
            render(&shell);
        }
    });
    window.add_event_listener_with_callback("popstate", popstate.as_ref().unchecked_ref())?;
    popstate.forget();

    // 窓の大きさが替わったら、絵を描き直す。
    let resize = Closure::<dyn FnMut()>::new({
        let shell = shell.clone();
        move || paint(&mut shell.borrow_mut())
    });
    window.add_event_listener_with_callback("resize", resize.as_ref().unchecked_ref())?;
    resize.forget();

    // 見方の tab。
    let click = Closure::<dyn FnMut(MouseEvent)>::new({
        let shell = shell.clone();
        move |event: MouseEvent| clicked(&shell, &event)
    });
    doc.add_event_listener_with_callback("click", click.as_ref().unchecked_ref())?;
    click.forget();

    if let Some(body) = doc.body() {
        body.dataset().set("state", "ready")?;
    }
    Ok(())
}

/// 押した物。見方の tab なら、読み込み直さずに見方を替える。
fn clicked(shell: &Shared, event: &MouseEvent) {
    let Some(tab) = event
        .target()
        .and_then(|target| target.dyn_into::<Element>().ok())
        .and_then(|element| element.closest("a[data-view]").ok().flatten())
    else {
        return;
    };
    // 新しいタブで開く押し方（Ctrl・Cmd・Shift・中の釦）は、ブラウザに任せる。
    if event.ctrl_key() || event.meta_key() || event.shift_key() || event.button() != 0 {
        return;
    }
    let id = tab.get_attribute("data-view").unwrap_or_default();
    let Some(view) = View::ALL.into_iter().find(|view| view.id() == id) else {
        return;
    };
    event.prevent_default();
    let pushed = shell.borrow_mut().screen.go(view);
    if let Some(url) = pushed {
        let history = web_sys::window().and_then(|window| window.history().ok());
        if let Some(Err(error)) =
            history.map(|h| h.push_state_with_url(&JsValue::NULL, "", Some(url)))
        {
            web_sys::console::error_2(&JsValue::from_str("URL を替えられない"), &error);
        }
        render(shell);
    }
}

/// 読む（読み直す）。前の頼みの答えがまだ無くても頼み直し、遅れて届いた古い答えは捨てる。
fn reload(shell: &Shared) {
    let id = shell.borrow_mut().screen.fetch();
    let shell = shell.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let answer = fetch(API).await;
        let used = shell.borrow_mut().screen.answered(id, answer);
        if used {
            render(&shell);
        }
    });
}

/// 同じ源の `url` を、ブラウザの fetch で読む。
async fn fetch(url: &str) -> Result<Vec<u8>, Failure> {
    let unreachable = |error: JsValue| {
        web_sys::console::warn_2(&JsValue::from_str(&format!("{url} が答えない")), &error);
        Failure::Unreachable
    };
    let window = web_sys::window().ok_or(Failure::Unreachable)?;
    // 待つ上限。過ぎたら fetch が断られ、答えが無いと見る。
    let init = web_sys::RequestInit::new();
    init.set_signal(Some(&web_sys::AbortSignal::timeout_with_u32(
        FETCH_TIMEOUT_MS,
    )));
    let response: web_sys::Response = JsFuture::from(window.fetch_with_str_and_init(url, &init))
        .await
        .map_err(unreachable)?
        .dyn_into()
        .map_err(unreachable)?;
    if !response.ok() {
        return Err(Failure::Answered(response.status()));
    }
    let body = JsFuture::from(response.array_buffer().map_err(unreachable)?)
        .await
        .map_err(unreachable)?;
    Ok(js_sys::Uint8Array::new(&body).to_vec())
}

/// 全て描き直す（HTML の字・canvas・`data-` の欄）。
fn render(shared: &Shared) {
    let mut shell = shared.borrow_mut();
    // 使う人の所の時差（UTC からの分。`getTimezoneOffset` は符号が逆）。
    let offset = -(js_sys::Date::new_0().get_timezone_offset() as i32);
    if let Err(error) = shell.page.render(&shell.screen, offset) {
        web_sys::console::error_2(&JsValue::from_str("字を置けない"), &error);
    }
    paint(&mut shell);
}

/// canvas を描き直し、`data-` の欄を書く。
fn paint(shell: &mut Shell) {
    if let Some(painter) = &mut shell.painter {
        let (width, height) = painter.css_size();
        let quads = shell
            .screen
            .board()
            .map(|board| base(board, width, height))
            .unwrap_or_default();
        let ratio = web_sys::window().map_or(1.0, |window| window.device_pixel_ratio());
        painter.load(&floats(&quads), ratio);
        painter.draw(js_sys::Date::now() / 1000.0);
        shell.quads = quads.len();
    }
    write(shell);
}

/// 今の path（`location.pathname`）。
fn path() -> String {
    web_sys::window()
        .and_then(|window| window.location().pathname().ok())
        .unwrap_or_default()
}

/// 今の状態を、`document.body` の `data-` の欄に書く。
fn write(shell: &Shell) {
    let Some(body) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.body())
    else {
        return;
    };
    let status = shell.screen.status();
    let quads = shell.quads.to_string();
    let data = body.dataset();
    for (name, value) in [
        ("lang", status.lang),
        ("view", status.view),
        ("canvas", status.canvas),
        ("board", status.board),
        ("permits", status.permits.as_str()),
        ("upcoming", status.upcoming.as_str()),
        ("runs", status.runs.as_str()),
        ("asks", status.asks.as_str()),
        ("notices", status.notices.as_str()),
        ("load", status.load.as_str()),
        ("quads", quads.as_str()),
    ] {
        if let Err(error) = data.set(name, value) {
            web_sys::console::warn_2(
                &JsValue::from_str(&format!("data-{name} を書けない")),
                &error,
            );
        }
    }
}
