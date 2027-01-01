//! canvas の横に置く HTML（wasm の時だけ）: 上の帯（名とバージョン・見方の tab・読んだ時刻）・読みの字・横の一覧。
//! 字は全て HTML の字（`textContent`。HTML として読ませない）なので、選べて、ブラウザの検索で引ける。
//! 見た目は `app.css` に書き、ここは要素と class と `data-` の欄だけを置く（style の字は書かない。絵に重ねる字の位置だけ、CSSOM で `left`・`top` を置く）。
//! 押した時の動き（tab の `data-view`）は `web.rs` が、`document` で 1 度だけ聞く。
use resource_scheduler_view_core::board::Board;
use resource_scheduler_view_core::hands::{NAME_MAX, WHY_MAX};
use resource_scheduler_view_core::{NAME, VERSION};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{Document, Element, HtmlElement, HtmlInputElement};

use crate::hands::{Form, NUMBERS};
use crate::list::{Group, clock, groups};
use crate::ring::Label;
use crate::state::{Screen, View};
use crate::words::{Lang, known, t, t_with};

/// 字を置く要素（`index.html` に在る物）。
pub struct Page {
    doc: Document,
    band: Element,
    note: Element,
    no_canvas: Element,
    labels: Element,
    list: Element,
    canvas: Element,
    licenses: Element,
    /// 手の卓の枠（一覧と違い、読み直すたびには作り直さない。書きかけの欄を消さないため）。
    hands: Element,
}

impl Page {
    /// `index.html` の要素を引く。
    pub fn find(doc: Document) -> Result<Self, JsValue> {
        let get = |id: &str| {
            doc.get_element_by_id(id)
                .ok_or_else(|| JsValue::from_str(&format!("#{id} が無い")))
        };
        Ok(Self {
            band: get("band")?,
            note: get("note")?,
            no_canvas: get("no-canvas")?,
            labels: get("labels")?,
            list: get("list")?,
            canvas: get("screen")?,
            licenses: get("licenses")?,
            hands: get("hands")?,
            doc,
        })
    }

    /// `parent` の下に足す（`words` が空なら、字は置かない）。
    fn add(
        &self,
        parent: &Element,
        tag: &str,
        class: &str,
        words: &str,
    ) -> Result<Element, JsValue> {
        let element = self.doc.create_element(tag)?;
        if !class.is_empty() {
            element.set_class_name(class);
        }
        if !words.is_empty() {
            element.set_text_content(Some(words));
        }
        parent.append_child(&element)?;
        Ok(element)
    }

    /// 全て描き直す（上の帯・読みの字・一覧）。`offset_minutes` は、使う人の所の時差（UTC からの分）。
    pub fn render(&self, screen: &Screen, offset_minutes: i32) -> Result<(), JsValue> {
        let lang = screen.lang;
        if let Some(root) = self.doc.document_element() {
            root.set_attribute("lang", lang.id())?;
        }
        self.canvas
            .set_attribute("aria-label", t(lang, "canvas-label"))?;
        self.licenses.set_text_content(Some(t(lang, "licenses")));
        self.band(screen, offset_minutes)?;
        match screen.note() {
            Some(note) => {
                self.note.set_text_content(Some(&note));
                self.note.remove_attribute("hidden")?;
            }
            None => self.note.set_attribute("hidden", "")?,
        }
        // 絵を描けない時は、訳を出す（一覧は、そのまま出す）。
        if screen.no_canvas {
            self.no_canvas.set_text_content(Some(t(lang, "canvas-off")));
            self.no_canvas.remove_attribute("hidden")?;
        }
        self.list.set_text_content(None);
        if let Some(board) = screen.board() {
            for group in groups(board, lang, offset_minutes) {
                self.group(&group)?;
            }
            self.desk(board, lang, offset_minutes)?;
        }
        Ok(())
    }

    /// 手の卓。server が手の卓を入れて起きていれば、押す物を置く（1 度だけ作り、替わる所だけを書き直す）。
    /// 切なら、見るだけと 1 行出す。
    fn desk(&self, board: &Board, lang: Lang, offset_minutes: i32) -> Result<(), JsValue> {
        let state = if board.hands { "on" } else { "off" };
        let built = self.hands.get_attribute("data-hands").as_deref() == Some(state)
            && self.hands.get_attribute("data-lang").as_deref() == Some(lang.id());
        if !built {
            self.hands.set_text_content(None);
            self.hands.set_attribute("data-hands", state)?;
            self.hands.set_attribute("data-lang", lang.id())?;
            self.hands.remove_attribute("hidden")?;
            if !board.hands {
                self.add(&self.hands, "p", "readonly", t(lang, "hands-off"))?;
                return Ok(());
            }
            self.add(&self.hands, "h2", "", t(lang, "hands-title"))?;
            self.add(&self.hands, "p", "hint", t(lang, "hands-hint"))?;
            let signed = self.add(&self.hands, "div", "fields", "")?;
            self.field(&signed, "hands-by", t(lang, "hands-by"), "text", NAME_MAX)?;
            self.field(
                &signed,
                "hands-why",
                t(lang, "hands-why-label"),
                "text",
                WHY_MAX,
            )?;
            let auto = self.add(&self.hands, "div", "hand", "")?;
            self.add(&auto, "span", "now", "")?.set_id("hands-auto-now");
            let press = self.add(&auto, "button", "", "")?;
            press.set_attribute("type", "button")?;
            press.set_attribute("data-hand", "auto")?;
            let scope = self.add(&self.hands, "div", "hand", "")?;
            self.add(&scope, "h3", "", t(lang, "hands-scope"))?;
            let fields = self.add(&scope, "div", "fields", "")?;
            self.field(&fields, "hands-kinds", t(lang, "auto-kinds"), "text", 200)?;
            for (id, word) in NUMBERS {
                self.field(&fields, &format!("hands-{id}"), t(lang, word), "text", 9)?
                    .set_attribute("inputmode", "numeric")?;
            }
            let put = self.add(&scope, "button", "", t(lang, "hands-scope-put"))?;
            put.set_attribute("type", "button")?;
            put.set_attribute("data-hand", "scope")?;
            self.add(&self.hands, "ul", "rows", "")?
                .set_id("hands-notices");
            let result = self.add(&self.hands, "p", "result", "")?;
            result.set_id("hands-result");
            result.set_attribute("role", "status")?;
        }
        if !board.hands {
            return Ok(());
        }
        // 替わる所: 自動の今と釦の向き・範囲の欄（初めて読めた時だけ入れる）・知らせごとの釦。
        let auto = board.auto.ready();
        if let Some(now) = self.doc.get_element_by_id("hands-auto-now") {
            let words = auto.map_or_else(String::new, |a| {
                format!(
                    "{}: {}",
                    t(lang, "auto-state"),
                    t(lang, if a.on { "auto-on" } else { "auto-off" })
                )
            });
            now.set_text_content(Some(&words));
        }
        if let Ok(Some(press)) = self.hands.query_selector("button[data-hand=\"auto\"]") {
            match auto {
                Some(a) => {
                    // 押すと替わる先（今が入なら止める）。
                    press.set_attribute("data-on", if a.on { "false" } else { "true" })?;
                    press.set_text_content(Some(t(
                        lang,
                        if a.on {
                            "hands-auto-stop"
                        } else {
                            "hands-auto-resume"
                        },
                    )));
                    press.remove_attribute("disabled")?;
                }
                None => press.set_attribute("disabled", "")?,
            }
        }
        if let Some(a) = auto
            && self.hands.get_attribute("data-filled").is_none()
        {
            let filled = Form::filled(a);
            self.set("hands-kinds", &filled.kinds);
            for ((id, _), value) in NUMBERS.iter().zip(&filled.numbers) {
                self.set(&format!("hands-{id}"), value);
            }
            self.hands.set_attribute("data-filled", "")?;
        }
        if let Some(rows) = self.doc.get_element_by_id("hands-notices") {
            rows.set_text_content(None);
            for notice in board.notices.ready().into_iter().flatten() {
                let item = self.add(&rows, "li", "row", "")?;
                self.add(&item, "span", "head", &clock(notice.at, offset_minutes))?;
                self.add(&item, "span", "body", &known(lang, "notice", &notice.kind))?;
                let take = self.add(&item, "button", "", t(lang, "hands-take"))?;
                take.set_attribute("type", "button")?;
                take.set_attribute("data-hand", "take")?;
                take.set_attribute("data-id", &notice.id.to_string())?;
            }
        }
        Ok(())
    }

    /// 名の付いた欄を 1 つ足す（`<label>` と `<input>`）。
    fn field(
        &self,
        parent: &Element,
        id: &str,
        words: &str,
        kind: &str,
        max: usize,
    ) -> Result<Element, JsValue> {
        let label = self.add(parent, "label", "", words)?;
        label.set_attribute("for", id)?;
        let input = self.add(parent, "input", "", "")?;
        input.set_id(id);
        input.set_attribute("type", kind)?;
        input.set_attribute("maxlength", &max.to_string())?;
        input.set_attribute("autocomplete", "off")?;
        Ok(input)
    }

    fn input(&self, id: &str) -> Option<HtmlInputElement> {
        self.doc.get_element_by_id(id)?.dyn_into().ok()
    }

    fn set(&self, id: &str, value: &str) {
        if let Some(input) = self.input(id) {
            input.set_value(value);
        }
    }

    /// 卓に書いた欄を読む。
    pub fn form(&self) -> Form {
        let value = |id: &str| {
            self.input(id)
                .map(|input| input.value())
                .unwrap_or_default()
        };
        Form {
            by: value("hands-by"),
            why: value("hands-why"),
            kinds: value("hands-kinds"),
            numbers: NUMBERS.map(|(id, _)| value(&format!("hands-{id}"))),
        }
    }

    /// 卓の結果の字を書く（通ったかを `data-ok` に書く）。
    pub fn result(&self, ok: bool, words: &str) {
        if let Some(result) = self.doc.get_element_by_id("hands-result") {
            result.set_text_content(Some(words));
            let _ = result.set_attribute("data-ok", if ok { "true" } else { "false" });
        }
    }

    /// 絵に重ねる字を置き直す（位置は、style の値として書く。`style` 属性の字は書かない）。
    pub fn labels(&self, labels: &[Label]) -> Result<(), JsValue> {
        self.labels.set_text_content(None);
        for label in labels {
            let tag: HtmlElement = self.doc.create_element("span")?.dyn_into()?;
            tag.set_class_name(&format!("tag tag-{}", label.kind));
            tag.set_text_content(Some(&label.text));
            let style = tag.style();
            style.set_property("left", &format!("{:.1}px", label.x))?;
            style.set_property("top", &format!("{:.1}px", label.y))?;
            self.labels.append_child(&tag)?;
        }
        Ok(())
    }

    fn band(&self, screen: &Screen, offset_minutes: i32) -> Result<(), JsValue> {
        let lang = screen.lang;
        self.band.set_text_content(None);
        self.add(&self.band, "h1", "name", NAME)?;
        self.add(
            &self.band,
            "span",
            "version",
            &t_with(lang, "version", &[("version", VERSION)]),
        )?;
        let nav = self.add(&self.band, "nav", "views", "")?;
        nav.set_attribute("aria-label", t(lang, "views"))?;
        for view in View::ALL {
            let tab = self.add(&nav, "a", "view", t(lang, view.word()))?;
            tab.set_attribute("href", view.path())?;
            tab.set_attribute("data-view", view.id())?;
            if view == screen.view {
                tab.set_attribute("aria-current", "page")?;
            }
        }
        if let Some(board) = screen.board() {
            let time = clock(board.as_of, offset_minutes);
            self.add(
                &self.band,
                "span",
                "as-of",
                &t_with(lang, "as-of", &[("time", &time)]),
            )?;
        }
        Ok(())
    }

    fn group(&self, group: &Group) -> Result<(), JsValue> {
        let section = self.add(&self.list, "section", "group", "")?;
        section.set_attribute("data-group", group.id)?;
        let title = self.add(&section, "h2", "", &group.title)?;
        if let Some(count) = group.count {
            self.add(&title, "span", "count", &count.to_string())?;
        }
        if let Some(note) = &group.note {
            self.add(&section, "p", "empty", note)?;
        }
        if group.rows.is_empty() {
            return Ok(());
        }
        let rows = self.add(&section, "ul", "rows", "")?;
        for row in &group.rows {
            let item = self.add(&rows, "li", "row", "")?;
            self.add(&item, "span", "head", &row.head)?;
            self.add(&item, "span", "body", &row.body)?;
            if !row.sub.is_empty() {
                self.add(&item, "span", "sub", &row.sub)?;
            }
            if !row.marks.is_empty() {
                let marks = self.add(&item, "span", "marks", "")?;
                for mark in &row.marks {
                    self.add(&marks, "span", "mark", mark)?;
                }
            }
        }
        Ok(())
    }
}
