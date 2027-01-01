//! ブラウザの入口（wasm の時だけ）。JavaScript（`boot.js`）が [`start`] を呼ぶ。
//!
//! ここは薄い層:
//! - ブラウザの言葉（`navigator.language`）と path（`location.pathname`）を、状態（[`Screen`]）に渡す。戻る・進む（`popstate`）でも。
//! - `/api/board` を、開いた時と 5 秒ごとに、同じ源の fetch で読む（CSP の `connect-src 'self'`。待つのは 8 秒まで）。
//! - WebGL2 を使えないブラウザでも起きる（絵の代わりに訳を出し、字の一覧は出す）。
//! - 見方の tab を押したら、読み込み直さずに見方を替え、履歴に積む（`pushState`）。新しいタブで開く押し方は、ブラウザに任せる。
//! - 描き直す: HTML の字（`page.rs`）と、canvas の絵（`gl.rs`。窓の大きさが替わった時も）。
//! - 今の状態を、`document.body` の `data-` の欄に書く（`data-state`・`data-lang`・`data-view`・`data-canvas`・`data-board`・`data-permits`・
//!   `data-upcoming`・`data-runs`・`data-asks`・`data-notices`・`data-load`・`data-quads`・`data-ring-*`・`data-lanes-*`・`data-road-*`。ブラウザの試験が読む）。
//! - 絵に動く物（脈・粒）が在る間は、毎秒 20 こままで描き直す（`prefers-reduced-motion` なら動かさない）。
//! - 奥行きの道では、絵を掴んで動かすと目の向きが替わり、2 度続けて押すと戻る（`pointerdown`・`pointermove`・`dblclick`）。掴むのは 1 本の指だけで、描き直すのは次のこま。
//!
//! 聞き手（Closure）は、page の続く間ずっと要るので、`forget` で持ち続ける。
use std::cell::RefCell;
use std::rc::Rc;

use resource_scheduler_view_core::board::API;
use resource_scheduler_view_core::hands::{HEADER, HEADER_VALUE};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Element, Event, HtmlCanvasElement, MouseEvent, PointerEvent};

use crate::gl::Painter;
use crate::hands::{Call, outcome, unanswered, unsent};
use crate::lanes::lanes;
use crate::page::Page;
use crate::paint::{floats, patch_floats};
use crate::ring::{Input, Scene, ring};
use crate::road::{Eye, road};
use crate::state::{FETCH_TIMEOUT_MS, Failure, REFRESH_MS, Screen, View};
use crate::words::Lang;

/// 画面とブラウザのつなぎ。
struct Shell {
    screen: Screen,
    page: Page,
    /// 絵の描き手。WebGL2 を使えなければ無い（字の一覧だけを出す）。
    painter: Option<Painter>,
    /// 描いた絵（四角の数と、時計の輪の物の数を `data-` の欄に書く）。
    scene: Scene,
    /// 中心の光に出している load（読んだ値へ、動きのこまごとに寄せる）。
    load: Option<f64>,
    /// 動きのこまを前に描いた時刻（UNIX のミリ秒）。
    drawn: f64,
    /// 動きを抑える（`prefers-reduced-motion`）。
    still: bool,
    /// 奥行きの道の、目の向き。
    eye: Eye,
    /// 絵を掴んでいる間の、掴んだ指（pointer の番号）と、その前の位置。
    held: Option<(i32, f32, f32)>,
    /// 目の向きが替わった（次のこまで描き直す）。
    turned: bool,
}

type Shared = Rc<RefCell<Shell>>;

/// こまごとに呼ぶ聞き手。
type Tick = Closure<dyn FnMut()>;

/// 動きのこまの間（ミリ秒）。
const FRAME_MS: f64 = 50.0;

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
    let painter = Painter::new(canvas.clone())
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
        scene: Scene::default(),
        load: None,
        drawn: 0.0,
        still: window
            .match_media("(prefers-reduced-motion: reduce)")
            .ok()
            .flatten()
            .is_some_and(|query| query.matches()),
        eye: Eye::default(),
        held: None,
        turned: false,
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

    // 奥行きの道: 絵を掴んで動かすと、目の向きが替わる。2 度続けて押すと、まっすぐに戻る。
    let down = Closure::<dyn FnMut(PointerEvent)>::new({
        let (shell, canvas) = (shell.clone(), canvas.clone());
        move |event: PointerEvent| {
            let mut shell = shell.borrow_mut();
            // 掴むのは 1 本の指だけ（掴んでいる間の、ほかの指は受けない）。
            if shell.screen.view == View::Road && event.button() == 0 && shell.held.is_none() {
                shell.held = Some((
                    event.pointer_id(),
                    event.client_x() as f32,
                    event.client_y() as f32,
                ));
                // 指が canvas の外へ出ても、離すまで追う。
                let _ = canvas.set_pointer_capture(event.pointer_id());
            }
        }
    });
    canvas.add_event_listener_with_callback("pointerdown", down.as_ref().unchecked_ref())?;
    down.forget();
    let moved = Closure::<dyn FnMut(PointerEvent)>::new({
        let shell = shell.clone();
        move |event: PointerEvent| {
            let mut shell = shell.borrow_mut();
            let Some((id, x, y)) = shell.held else {
                return;
            };
            if id != event.pointer_id() {
                return;
            }
            // 離した知らせが届かなかった時（釦がもう押されていない）と、見方が替わった時は、掴みを解く。
            if event.buttons() & 1 == 0 || shell.screen.view != View::Road {
                shell.held = None;
                return;
            }
            let at = (event.client_x() as f32, event.client_y() as f32);
            shell.eye = shell.eye.turned(at.0 - x, at.1 - y);
            shell.held = Some((id, at.0, at.1));
            // 描き直すのは、次のこま（動かすたびには描かない）。
            shell.turned = true;
        }
    });
    canvas.add_event_listener_with_callback("pointermove", moved.as_ref().unchecked_ref())?;
    moved.forget();
    let up = Closure::<dyn FnMut(PointerEvent)>::new({
        let shell = shell.clone();
        move |event: PointerEvent| {
            let mut shell = shell.borrow_mut();
            if shell.held.is_some_and(|held| held.0 == event.pointer_id()) {
                shell.held = None;
            }
        }
    });
    for name in ["pointerup", "pointercancel", "lostpointercapture"] {
        canvas.add_event_listener_with_callback(name, up.as_ref().unchecked_ref())?;
    }
    up.forget();
    let straight = Closure::<dyn FnMut()>::new({
        let shell = shell.clone();
        move || {
            let mut shell = shell.borrow_mut();
            if shell.screen.view == View::Road {
                shell.eye = Eye::default();
                paint(&mut shell);
            }
        }
    });
    canvas.add_event_listener_with_callback("dblclick", straight.as_ref().unchecked_ref())?;
    straight.forget();

    // ブラウザが WebGL の context を取り上げた時（GPU の process の落ちなど）。
    // 既定の扱いを止めておくと、戻った時に知らせが来る。戻ったら、page を読み込み直して
    // 描く物（program・buffer）を作り直す（持っている状態は /api/board から 1 度で戻る）。
    let lost = Closure::<dyn FnMut(Event)>::new(|event: Event| event.prevent_default());
    canvas.add_event_listener_with_callback("webglcontextlost", lost.as_ref().unchecked_ref())?;
    lost.forget();
    let restored = Closure::<dyn FnMut()>::new({
        let window = window.clone();
        move || {
            let _ = window.location().reload();
        }
    });
    canvas.add_event_listener_with_callback(
        "webglcontextrestored",
        restored.as_ref().unchecked_ref(),
    )?;
    restored.forget();

    // 動く物（脈・粒）が在る間は、こまごとに描き直す。
    let again: Rc<RefCell<Option<Tick>>> = Rc::new(RefCell::new(None));
    let next = Closure::<dyn FnMut()>::new({
        let (shell, again) = (shell.clone(), again.clone());
        move || {
            frame(&mut shell.borrow_mut());
            request(again.borrow().as_ref());
        }
    });
    *again.borrow_mut() = Some(next);
    request(again.borrow().as_ref());

    if let Some(body) = doc.body() {
        body.dataset().set("state", "ready")?;
    }
    Ok(())
}

/// 手の卓の釦を押した時: 書いた欄から要求を作り（名と訳が無い・数の形が違えば、送らずに訳を出す）、送って、結果を卓に出す。
fn pressed(shell: &Shared, press: &Element) {
    let call = {
        let shell = shell.borrow();
        let form = shell.page.form();
        let call = match press.get_attribute("data-hand").as_deref() {
            Some("auto") => form.auto(press.get_attribute("data-on").as_deref() == Some("true")),
            Some("scope") => form.scope(),
            Some("take") => {
                let Some(id) = press
                    .get_attribute("data-id")
                    .and_then(|id| id.parse().ok())
                else {
                    return;
                };
                form.take(id)
            }
            _ => return,
        };
        match call {
            Ok(call) => call,
            Err(why) => {
                shell.page.result(false, &unsent(shell.screen.lang, &why));
                return;
            }
        }
    };
    let shell = shell.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let answer = send(&call).await;
        {
            let shell = shell.borrow();
            let lang = shell.screen.lang;
            let (ok, words) = match &answer {
                Some((status, body)) => outcome(lang, *status, body),
                None => (false, unanswered(lang)),
            };
            shell.page.result(ok, &words);
        }
        // 書いた後の今を、すぐ読み直す。
        reload(&shell);
    });
}

/// 手の卓の要求を送る。答えの状態と本文（答えが無ければ `None`）。
/// 画面だけが付ける header と、JSON の本文の型を付ける（`Origin` はブラウザが付ける）。
async fn send(call: &Call) -> Option<(u16, Vec<u8>)> {
    let warn = |error: JsValue| {
        web_sys::console::warn_2(&JsValue::from_str("手の卓の要求が答えない"), &error);
    };
    let window = web_sys::window()?;
    let headers = web_sys::Headers::new().map_err(warn).ok()?;
    headers
        .set("content-type", "application/json")
        .map_err(warn)
        .ok()?;
    headers.set(HEADER, HEADER_VALUE).map_err(warn).ok()?;
    let init = web_sys::RequestInit::new();
    init.set_method(call.method);
    init.set_headers(&headers);
    init.set_body(&JsValue::from_str(&call.body));
    init.set_signal(Some(&web_sys::AbortSignal::timeout_with_u32(
        FETCH_TIMEOUT_MS,
    )));
    let response: web_sys::Response =
        JsFuture::from(window.fetch_with_str_and_init(&call.path, &init))
            .await
            .map_err(warn)
            .ok()?
            .dyn_into()
            .map_err(warn)
            .ok()?;
    let status = response.status();
    let body = JsFuture::from(response.array_buffer().map_err(warn).ok()?)
        .await
        .map_err(warn)
        .ok()?;
    Some((status, js_sys::Uint8Array::new(&body).to_vec()))
}

/// 押した物。手の卓の釦なら、その操作を送る。見方の tab なら、読み込み直さずに見方を替える。
fn clicked(shell: &Shared, event: &MouseEvent) {
    let target = event
        .target()
        .and_then(|target| target.dyn_into::<Element>().ok());
    if let Some(press) = target
        .as_ref()
        .and_then(|element| element.closest("button[data-hand]").ok().flatten())
    {
        pressed(shell, &press);
        return;
    }
    let Some(tab) = target.and_then(|element| element.closest("a[data-view]").ok().flatten())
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
    if let Err(error) = shell.page.render(&shell.screen, offset()) {
        web_sys::console::error_2(&JsValue::from_str("字を置けない"), &error);
    }
    paint(&mut shell);
}

/// 次のこまで `next` を呼ぶように頼む。
fn request(next: Option<&Tick>) {
    let (Some(window), Some(next)) = (web_sys::window(), next) else {
        return;
    };
    if let Err(error) = window.request_animation_frame(next.as_ref().unchecked_ref()) {
        web_sys::console::warn_2(&JsValue::from_str("次のこまを頼めない"), &error);
    }
}

/// 使う人の所の時差（UTC からの分。`getTimezoneOffset` は符号が逆）。
fn offset() -> i32 {
    -(js_sys::Date::new_0().get_timezone_offset() as i32)
}

/// 今の見方の絵。`now` は UNIX のミリ秒。
fn picture(shell: &Shell, (width, height): (f32, f32), now: f64) -> Scene {
    let Some(board) = shell.screen.board() else {
        return Scene::default();
    };
    let input = Input {
        board,
        width,
        height,
        now: now as i64,
        offset_minutes: offset(),
        seconds: if shell.still { 0.0 } else { now / 1000.0 },
        load: shell.load,
    };
    match shell.screen.view {
        View::Ring => ring(&input),
        View::Lanes => lanes(&input),
        View::Road => road(&input, shell.eye),
    }
}

/// 明滅に使う時刻（秒）。動きを抑える時は 0。
fn beat(shell: &Shell, now: f64) -> f64 {
    if shell.still { 0.0 } else { now / 1000.0 }
}

/// canvas を描き直し、絵に重ねる字と `data-` の欄を書く。
fn paint(shell: &mut Shell) {
    let now = js_sys::Date::now();
    let size = shell.painter.as_ref().map(Painter::css_size);
    let scene = size.map_or_else(Scene::default, |size| picture(shell, size, now));
    let seconds = beat(shell, now);
    if let Some(painter) = &mut shell.painter {
        let ratio = web_sys::window().map_or(1.0, |window| window.device_pixel_ratio());
        painter.load(&vertices(&scene), ratio);
        painter.draw(seconds);
    }
    if let Err(error) = shell.page.labels(&scene.labels) {
        web_sys::console::error_2(&JsValue::from_str("絵の字を置けない"), &error);
    }
    shell.scene = scene;
    write(shell);
}

/// 絵の頂点の数の並び（四角と、角を名指した四辺形）。
fn vertices(scene: &Scene) -> Vec<f32> {
    let mut out = floats(&scene.quads);
    out.extend(patch_floats(&scene.patches));
    out
}

/// 動きの 1 こま。動く物が在る時だけ、絵を描き直す（字と `data-` の欄は、読み直した時に書く）。
fn frame(shell: &mut Shell) {
    // 目の向きが替わっていたら、字も合わせて描き直す（動きを抑える時も）。
    if shell.turned {
        shell.turned = false;
        paint(shell);
        return;
    }
    if shell.still || !shell.scene.animated {
        return;
    }
    // 脈と粒はゆっくり動くので、描くのは毎秒 20 こままで（開いたままの画面が GPU と CPU を使い続けない）。
    let now = js_sys::Date::now();
    if now - shell.drawn < FRAME_MS {
        return;
    }
    shell.drawn = now;
    let Some(size) = shell.painter.as_ref().map(Painter::css_size) else {
        return;
    };
    // 中心の光の load を、読んだ値へ少しずつ寄せる（値の替わりを滑らかに見せる）。
    let read = shell
        .screen
        .board()
        .and_then(|board| board.state.ready())
        .and_then(|state| state.load1);
    shell.load = match (shell.load, read) {
        (Some(shown), Some(read)) => Some(shown + (read - shown) * 0.15),
        (_, read) => read,
    };
    let scene = picture(shell, size, now);
    if let Some(painter) = &mut shell.painter {
        painter.update(&vertices(&scene));
        painter.draw(now / 1000.0);
    }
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
    let quads = (shell.scene.quads.len() + shell.scene.patches.len()).to_string();
    // 見方ごとの絵の物の数（今の見方の欄だけに書き、ほかの見方の欄は空）。
    let scene = &shell.scene;
    let read = shell.screen.board().is_some();
    let counts = |view: View| {
        let count = |n: usize| {
            if read && shell.screen.view == view {
                n.to_string()
            } else {
                String::new()
            }
        };
        [
            count(scene.permits),
            count(scene.asks),
            count(scene.runs),
            count(scene.tracks),
        ]
    };
    let (ring, lanes, road) = (counts(View::Ring), counts(View::Lanes), counts(View::Road));
    // 奥行きの道の、目の向き（度。まっすぐなら 0。ほかの見方では空）。
    let yaw = if shell.screen.view == View::Road {
        format!("{:.0}", shell.eye.yaw.to_degrees())
    } else {
        String::new()
    };
    let hands = match shell.screen.board() {
        Some(board) if board.hands => "on",
        Some(_) => "off",
        None => "",
    };
    let data = body.dataset();
    if let Err(error) = data.set("hands", hands) {
        web_sys::console::warn_2(&JsValue::from_str("data-hands を書けない"), &error);
    }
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
        ("ringPermits", ring[0].as_str()),
        ("ringAsks", ring[1].as_str()),
        ("ringRuns", ring[2].as_str()),
        ("ringTracks", ring[3].as_str()),
        ("lanesPermits", lanes[0].as_str()),
        ("lanesAsks", lanes[1].as_str()),
        ("lanesRuns", lanes[2].as_str()),
        ("lanesTracks", lanes[3].as_str()),
        ("roadPermits", road[0].as_str()),
        ("roadAsks", road[1].as_str()),
        ("roadRuns", road[2].as_str()),
        ("roadTracks", road[3].as_str()),
        ("roadYaw", yaw.as_str()),
    ] {
        if let Err(error) = data.set(name, value) {
            web_sys::console::warn_2(
                &JsValue::from_str(&format!("data-{name} を書けない")),
                &error,
            );
        }
    }
}
