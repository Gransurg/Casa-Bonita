use crate::notes::card::build_note_card;
use adw::prelude::*;
use ebook_db::{AnnotationRecord, AnnotationRepository};
use gtk4::{Box, Button, Label, Orientation, PolicyType, Popover, ScrolledWindow};
use rusqlite::Connection;
use std::cell::RefCell;
use std::rc::Rc;

pub fn create_header_bookmarks_popover<F>(
    parent_btn: &Button,
    db_conn: Rc<RefCell<Connection>>,
    books: Rc<RefCell<Vec<(i64, bool, ebook_parsers::ParsedBook)>>>,
    on_jump_to_bookmark: F,
) -> Popover
where
    F: Fn(usize, usize, usize, Option<String>) + 'static,
{
    let popover = Popover::builder()
        .autohide(true)
        .width_request(380)
        .height_request(440)
        .build();
    popover.set_parent(parent_btn);

    let scroll = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vexpand(true)
        .build();

    let container = Box::new(Orientation::Vertical, 10);
    container.set_margin_start(14);
    container.set_margin_end(14);
    container.set_margin_top(14);
    container.set_margin_bottom(14);

    let title_lbl = Label::builder()
        .label("Закладки и заметки")
        .halign(gtk4::Align::Start)
        .css_classes(vec!["title-4".to_string()])
        .build();
    container.append(&title_lbl);

    let list_box = Box::new(Orientation::Vertical, 10);
    container.append(&list_box);
    scroll.set_child(Some(&container));
    popover.set_child(Some(&scroll));

    let jump_cb = Rc::new(on_jump_to_bookmark);
    let refresh_slot: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));

    let refresh_fn: Rc<dyn Fn()> = {
        let list_ref = list_box.clone();
        let db_ref = db_conn.clone();
        let books_ref = books.clone();
        let jump_ref = jump_cb.clone();
        let popover_ref = popover.clone();
        let slot_ref = refresh_slot.clone();

        Rc::new(move || {
            while let Some(child) = list_ref.first_child() {
                list_ref.remove(&child);
            }

            let mut items: Vec<(usize, AnnotationRecord, String, String)> = Vec::new();
            {
                let conn = db_ref.borrow();
                let b_guard = books_ref.borrow();

                for (book_idx, (b_id, _, parsed_book)) in b_guard.iter().enumerate() {
                    if let Ok(notes) = AnnotationRepository::get_notes_by_book(&conn, *b_id) {
                        for rec in notes {
                            let ch_title = parsed_book
                                .chapters
                                .get(rec.chapter_index)
                                .map(|c| c.title.clone())
                                .filter(|t| !t.trim().is_empty())
                                .unwrap_or_else(|| format!("Глава {}", rec.chapter_index + 1));

                            items.push((book_idx, rec, parsed_book.title.clone(), ch_title));
                        }
                    }
                }
            }

            if items.is_empty() {
                let empty_lbl = Label::builder()
                    .label("Сохранённых закладок и заметок пока нет")
                    .wrap(true)
                    .halign(gtk4::Align::Start)
                    .css_classes(vec!["dim-label".to_string(), "caption".to_string()])
                    .build();
                list_ref.append(&empty_lbl);
                return;
            }

            for (book_idx, record, book_title, ch_title) in items {
                let note_id = record.id;
                let target_chapter = record.chapter_index;
                let target_page = record.page_index;

                let jump_target_text = record
                    .text_content
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| {
                        record
                            .note_content
                            .clone()
                            .filter(|s| !s.trim().is_empty())
                    });

                let header_title = format!("{} · {}", book_title, ch_title);
                let jump_inner = jump_ref.clone();
                let pop_inner = popover_ref.clone();
                let db_del = db_ref.clone();
                let slot_del = slot_ref.clone();

                let card = build_note_card(
                    &record,
                    &header_title,
                    Rc::new(move || {
                        pop_inner.popdown();
                        jump_inner(
                            book_idx,
                            target_chapter,
                            target_page,
                            jump_target_text.clone(),
                        );
                    }),
                    Rc::new(move || {
                        {
                            let conn = db_del.borrow();
                            let _ = AnnotationRepository::delete_by_id(&conn, note_id);
                        }
                        if let Some(again) = slot_del.borrow().as_ref() {
                            again();
                        }
                    }),
                );
                list_ref.append(&card);
            }
        })
    };

    *refresh_slot.borrow_mut() = Some(refresh_fn.clone());

    let pop_for_show = popover.clone();
    popover.connect_show(move |_| {
        refresh_fn();
    });

    let btn_for_click = parent_btn.clone();
    btn_for_click.connect_clicked(move |_| {
        if pop_for_show.is_visible() {
            pop_for_show.popdown();
        } else {
            pop_for_show.popup();
        }
    });

    popover
}
