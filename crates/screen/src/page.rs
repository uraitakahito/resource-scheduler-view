//! canvas の横に置く HTML（wasm の時だけ）: 上の帯（名と版・見方の tab・読んだ時刻）・読みの字・横の一覧。
//! 字は全て HTML の字（`textContent`。HTML として読ませない）なので、選べて、ブラウザの検索で引ける。
//! 見た目は `app.css` に書き、ここは要素と class と `data-` の欄だけを置く（style の字は書かない。絵に重ねる字の位置だけ、CSSOM で `left`・`top` を置く）。
//! 押した時の動き（tab の `data-view`）は `web.rs` が、`document` で 1 度だけ聞く。
use resource_scheduler_view_core::{NAME, VERSION};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{Document, Element, HtmlElement};

use crate::list::{Group, clock, groups};
use crate::ring::Label;
use crate::state::{Screen, View};
use crate::words::{t, t_with};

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
        }
        Ok(())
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
