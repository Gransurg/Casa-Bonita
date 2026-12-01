use crate::views::create_book_card;
use adw::prelude::*;
use ebook_parsers::ParsedBook;
use gtk4::{Box, Label, Orientation, PolicyType, ScrolledWindow, Widget};
use std::rc::Rc;

const CARDS_PER_ROW: usize = 4;

pub fn create_all_books_view<F, D, T>(
    books: &[(i64, bool, ParsedBook)],
    filter_mode: &str,
    on_open_book: F,
    on_delete_book: D,
    on_toggle_favorite: T,
) -> Widget
where
    F: Fn(usize) + 'static,
    D: Fn(i64) + 'static,
    T: Fn(i64) + 'static,
{
    let open_book = Rc::new(on_open_book);
    let delete_book = Rc::new(on_delete_book);
    let toggle_favorite = Rc::new(on_toggle_favorite);

    let scrolled = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vexpand(true)
        .build();

    let content_box = Box::new(Orientation::Vertical, 24);
    content_box.set_margin_start(32);
    content_box.set_margin_end(32);
    content_box.set_margin_top(24);
    content_box.set_margin_bottom(24);

    let (title_text, subtitle_text, empty_text) = match filter_mode {
        "favorite" => (
            "Избранное".to_string(),
            format!("Всего в избранном: {}", books.len()),
            "В избранном пока нет книг".to_string(),
        ),
        "recent" => (
            "Недавно открытые".to_string(),
            format!("Всего недавно открытых: {}", books.len()),
            "Нет недавно открытых книг".to_string(),
        ),
        "read" => (
            "Прочитано".to_string(),
            format!("Всего прочитано: {}", books.len()),
            "Нет прочитанных книг".to_string(),
        ),
        _ => (
            "Все книги".to_string(),
            format!("Всего в библиотеке: {}", books.len()),
            "Пока нет добавленных книг".to_string(),
        ),
    };

    let header_box = Box::new(Orientation::Vertical, 6);
    let title_label = Label::builder()
        .label(&title_text)
        .halign(gtk4::Align::Start)
        .css_classes(vec!["title-1".to_string()])
        .build();
    let subtitle_label = Label::builder()
        .label(&subtitle_text)
        .halign(gtk4::Align::Start)
        .css_classes(vec!["dim-label".to_string()])
        .build();
    header_box.append(&title_label);
    header_box.append(&subtitle_label);
    content_box.append(&header_box);

    if books.is_empty() {
        let empty_lbl = Label::builder()
            .label(&empty_text)
            .halign(gtk4::Align::Start)
            .css_classes(vec!["dim-label".to_string()])
            .margin_top(24)
            .build();
        content_box.append(&empty_lbl);
    } else {
        let grid_box = Box::new(Orientation::Vertical, 24);
        grid_box.set_halign(gtk4::Align::Start);
        grid_box.set_valign(gtk4::Align::Start);
        grid_box.set_hexpand(false);
        grid_box.set_vexpand(false);

        let styles = [
            "book-cover-green",
            "book-cover-terracotta",
            "book-cover-slate",
            "book-cover-sand",
        ];

        for (row_idx, chunk) in books.chunks(CARDS_PER_ROW).enumerate() {
            let row_box = Box::new(Orientation::Horizontal, 18);
            row_box.set_halign(gtk4::Align::Start);
            row_box.set_valign(gtk4::Align::Start);
            row_box.set_hexpand(false);
            row_box.set_vexpand(false);

            for (col_idx, (book_id, is_fav, book)) in chunk.iter().enumerate() {
                let global_idx = row_idx * CARDS_PER_ROW + col_idx;
                let style = styles[global_idx % styles.len()];
                let cb_open = open_book.clone();
                let cb_del = delete_book.clone();
                let cb_fav = toggle_favorite.clone();
                let b_id = *book_id;
                let fav_state = *is_fav;

                let card = create_book_card(
                    &book.title,
                    &book.author,
                    &format!("Глав: {}", book.chapters.len()),
                    &book.cover,
                    style,
                    fav_state,
                    Some(Rc::new(move || cb_open(global_idx))),
                    Some(Rc::new(move || cb_del(b_id))),
                    Some(Rc::new(move || cb_fav(b_id))),
                );

                row_box.append(&card);
            }

            grid_box.append(&row_box);
        }

        content_box.append(&grid_box);
    }

    let footer = Label::builder()
        .label("Все книги доступны офлайн")
        .halign(gtk4::Align::Start)
        .css_classes(vec!["caption".to_string(), "dim-label".to_string()])
        .margin_top(12)
        .build();
    content_box.append(&footer);

    scrolled.set_child(Some(&content_box));
    scrolled.upcast()
}
