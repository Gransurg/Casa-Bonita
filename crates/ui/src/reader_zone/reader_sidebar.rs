use adw::prelude::*;
use ebook_parsers::ParsedBook;
use gtk4::{
    glib, Box, Button, GestureClick, Image, Label, Orientation, PolicyType, Revealer,
    RevealerTransitionType, ScrolledWindow, Separator, Stack, ToggleButton, Widget,
};
use rusqlite::Connection;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use crate::notes::NotesTab;

pub const SIDEBAR_TRANSITION_MS: u64 = 220;
const READER_SIDEBAR_WIDTH: i32 = 210;

struct TocRow {
    row_box: Box,
    title_lbl: Label,
}

pub struct ReaderSidebar {
    pub widget: Widget,
    pub hide_sidebar_btn: Button,
    revealer: Revealer,
    highlight_chapter_fn: Rc<dyn Fn(usize)>,
    refresh_notes_fn: Rc<dyn Fn()>,
}

impl ReaderSidebar {
    pub fn new(
        book: &ParsedBook,
        book_id: i64,
        db_conn: Rc<RefCell<Connection>>,
        on_chapter_selected: Rc<dyn Fn(usize)>,
        on_jump_to_note: Rc<dyn Fn(usize, usize, Option<String>)>,
    ) -> Self {
        let sidebar = Box::new(Orientation::Vertical, 0);
        sidebar.set_size_request(READER_SIDEBAR_WIDTH, -1);
        sidebar.set_width_request(READER_SIDEBAR_WIDTH);
        sidebar.set_hexpand(false);
        sidebar.set_halign(gtk4::Align::Start);
        sidebar.add_css_class("sidebar");

        let tabs_bar = Box::new(Orientation::Horizontal, 0);
        tabs_bar.set_homogeneous(true);

        let tab_toc = ToggleButton::builder()
            .label("Оглавление")
            .active(true)
            .css_classes(vec!["reader-tab".to_string()])
            .build();

        let tab_notes = ToggleButton::builder()
            .label("Заметки")
            .group(&tab_toc)
            .css_classes(vec!["reader-tab".to_string()])
            .build();

        tabs_bar.append(&tab_toc);
        tabs_bar.append(&tab_notes);
        sidebar.append(&tabs_bar);
        sidebar.append(&Separator::new(Orientation::Horizontal));

        let stack = Stack::new();
        stack.set_vexpand(true);

        let (toc_widget, highlight_chapter_fn) = build_toc_tab(book, on_chapter_selected);
        stack.add_named(&toc_widget, Some("toc"));

        let chapter_titles: Rc<Vec<String>> = Rc::new(
            book.chapters
                .iter()
                .enumerate()
                .map(|(i, ch)| {
                    if ch.title.trim().is_empty() {
                        format!("Глава {}", i + 1)
                    } else {
                        ch.title.clone()
                    }
                })
                .collect(),
        );

        let tab_notes_for_count = tab_notes.clone();
        let on_count_changed: Rc<dyn Fn(usize)> = Rc::new(move |count: usize| {
            if count > 0 {
                tab_notes_for_count.set_label(&format!("Заметки · {}", count));
            } else {
                tab_notes_for_count.set_label("Заметки");
            }
        });

        let notes_tab = NotesTab::new(
            book_id,
            chapter_titles,
            db_conn,
            on_jump_to_note,
            on_count_changed,
        );
        stack.add_named(&notes_tab.widget, Some("notes"));

        let refresh_notes_fn: Rc<dyn Fn()> = Rc::new(move || {
            notes_tab.refresh();
        });

        let stack_for_toc = stack.clone();
        tab_toc.connect_toggled(move |btn| {
            if btn.is_active() {
                stack_for_toc.set_visible_child_name("toc");
            }
        });

        let stack_for_notes = stack.clone();
        tab_notes.connect_toggled(move |btn| {
            if btn.is_active() {
                stack_for_notes.set_visible_child_name("notes");
            }
        });

        sidebar.append(&stack);
        sidebar.append(&Separator::new(Orientation::Horizontal));

        let sidebar_bottom = Box::new(Orientation::Vertical, 6);
        sidebar_bottom.set_margin_start(12);
        sidebar_bottom.set_margin_end(12);
        sidebar_bottom.set_margin_top(10);
        sidebar_bottom.set_margin_bottom(12);

        let format_str = match book.format {
            ebook_core::BookFormat::Txt => "TXT",
            ebook_core::BookFormat::Fb2 => "FB2",
            ebook_core::BookFormat::Epub => "EPUB",
        };
        let meta_text = match ebook_parsers::detect_book_language(book) {
            Some(lang_name) => format!("{} · {}", format_str, lang_name),
            None => format_str.to_string(),
        };
        let meta_label = Label::builder()
            .label(&meta_text)
            .halign(gtk4::Align::Start)
            .css_classes(vec!["caption".to_string(), "dim-label".to_string()])
            .build();

        let hide_btn_content = Box::new(Orientation::Horizontal, 8);
        hide_btn_content.set_halign(gtk4::Align::Start);
        let hide_icon = Image::from_icon_name("sidebar-show-symbolic");
        let hide_lbl = Label::builder()
            .label("Скрыть панель")
            .halign(gtk4::Align::Start)
            .css_classes(vec!["body".to_string()])
            .build();
        hide_btn_content.append(&hide_icon);
        hide_btn_content.append(&hide_lbl);

        let hide_sidebar_btn = Button::builder()
            .child(&hide_btn_content)
            .tooltip_text("Скрыть боковую панель")
            .css_classes(vec!["flat".to_string()])
            .halign(gtk4::Align::Fill)
            .build();

        sidebar_bottom.append(&meta_label);
        sidebar_bottom.append(&hide_sidebar_btn);
        sidebar.append(&sidebar_bottom);

        let revealer = Revealer::builder()
            .transition_type(RevealerTransitionType::SlideRight)
            .transition_duration(SIDEBAR_TRANSITION_MS as u32)
            .child(&sidebar)
            .reveal_child(true)
            .hexpand(false)
            .halign(gtk4::Align::Start)
            .build();
        revealer.set_size_request(READER_SIDEBAR_WIDTH, -1);
        revealer.set_width_request(READER_SIDEBAR_WIDTH);

        let widget = revealer.clone().upcast();

        Self {
            widget,
            hide_sidebar_btn,
            revealer,
            highlight_chapter_fn,
            refresh_notes_fn,
        }
    }

    pub fn toggle(&self) {
        let next_open = !self.revealer.reveals_child();
        if next_open {
            self.revealer.set_visible(true);
            self.revealer.set_reveal_child(true);
        } else {
            self.revealer.set_reveal_child(false);
            let rev_hide = self.revealer.clone();
            glib::timeout_add_local_once(
                Duration::from_millis(SIDEBAR_TRANSITION_MS),
                move || {
                    if !rev_hide.reveals_child() {
                        rev_hide.set_visible(false);
                    }
                },
            );
        }
    }

    pub fn highlight_chapter(&self, chapter_idx: usize) {
        (self.highlight_chapter_fn)(chapter_idx);
    }

    pub fn refresh_notes(&self) {
        (self.refresh_notes_fn)();
    }
}

fn build_toc_tab(
    book: &ParsedBook,
    on_chapter_selected: Rc<dyn Fn(usize)>,
) -> (Widget, Rc<dyn Fn(usize)>) {
    let scroll = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vexpand(true)
        .build();

    let list = Box::new(Orientation::Vertical, 4);
    list.set_margin_start(8);
    list.set_margin_end(8);
    list.set_margin_top(10);
    list.set_margin_bottom(10);

    let mut rows = Vec::with_capacity(book.chapters.len());

    for (i, chapter) in book.chapters.iter().enumerate() {
        let row_box = Box::new(Orientation::Horizontal, 8);
        row_box.set_margin_start(8);
        row_box.set_margin_end(8);
        row_box.set_margin_top(8);
        row_box.set_margin_bottom(8);
        row_box.add_css_class("chapter-row-box");

        let title_lbl = Label::builder()
            .label(&chapter.title)
            .halign(gtk4::Align::Start)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .hexpand(true)
            .css_classes(vec!["chapter-title-text".to_string()])
            .build();

        row_box.append(&title_lbl);

        let click_controller = GestureClick::new();
        let cb_select = on_chapter_selected.clone();

        click_controller.connect_released(move |_, _, _, _| {
            cb_select(i);
        });

        row_box.add_controller(click_controller);
        list.append(&row_box);

        rows.push(TocRow { row_box, title_lbl });
    }

    scroll.set_child(Some(&list));

    let rows_rc = Rc::new(rows);
    let highlight_chapter: Rc<dyn Fn(usize)> = {
        let rows_ref = rows_rc.clone();
        Rc::new(move |active_idx: usize| {
            for (idx, item) in rows_ref.iter().enumerate() {
                if idx == active_idx {
                    item.row_box.add_css_class("active-chapter");
                    item.title_lbl.add_css_class("heading");
                } else {
                    item.row_box.remove_css_class("active-chapter");
                    item.title_lbl.remove_css_class("heading");
                }
            }
        })
    };

    (scroll.upcast(), highlight_chapter)
}
