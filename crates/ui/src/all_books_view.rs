use crate::filters::{create_sort_filter_dropdown, sort_books_with_timestamps, SortMode};
use crate::views::{create_book_card, create_reading_banner};
use adw::prelude::*;
use ebook_parsers::ParsedBook;
use gtk4::{Box, FlowBox, Label, Orientation, PolicyType, ScrolledWindow, Widget};
use std::rc::Rc;

pub fn create_all_books_view<F, D, T, S>(
    books: &[(i64, bool, ParsedBook)],
    recent_book_progress: Option<(i64, f64, i32)>,
    filter_mode: &str,
    sort_mode: SortMode,
    on_open_book: F,
    on_delete_book: D,
    on_toggle_favorite: T,
    on_sort_change: S,
) -> Widget
where
    F: Fn(usize) + 'static,
    D: Fn(i64) + 'static,
    T: Fn(i64) + 'static,
    S: Fn(SortMode) + 'static,
{
    let open_book = Rc::new(on_open_book);
    let delete_book = Rc::new(on_delete_book);
    let toggle_favorite = Rc::new(on_toggle_favorite);
    let sort_change = Rc::new(on_sort_change);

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

    let header_row = Box::new(Orientation::Horizontal, 12);
    header_row.set_valign(gtk4::Align::Center);

    let header_box = Box::new(Orientation::Vertical, 6);
    header_box.set_hexpand(true);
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

    let sort_dropdown = create_sort_filter_dropdown(sort_mode, move |new_mode| {
        sort_change(new_mode);
    });

    header_row.append(&header_box);
    header_row.append(&sort_dropdown);
    content_box.append(&header_row);

    if let Some((recent_id, perc, ch)) = recent_book_progress {
        if let Some((idx, (_, _, recent_book))) = books
            .iter()
            .enumerate()
            .find(|(_, (id, _, _))| *id == recent_id)
        {
            let cb_banner = open_book.clone();
            let banner = create_reading_banner(
                recent_book,
                Some((perc, ch)),
                Rc::new(move || {
                    cb_banner(idx);
                }),
            );
            content_box.append(&banner);
        }
    }

    if books.is_empty() {
        let empty_lbl = Label::builder()
            .label(&empty_text)
            .halign(gtk4::Align::Start)
            .css_classes(vec!["dim-label".to_string()])
            .margin_top(24)
            .build();
        content_box.append(&empty_lbl);
    } else {
        let flow_box = FlowBox::builder()
            .row_spacing(24)
            .column_spacing(20)
            .homogeneous(true)
            .halign(gtk4::Align::Start)
            .valign(gtk4::Align::Start)
            .hexpand(true)
            .vexpand(true)
            .selection_mode(gtk4::SelectionMode::None)
            .min_children_per_line(1)
            .max_children_per_line(u32::MAX)
            .build();

        let styles = [
            "book-cover-green",
            "book-cover-terracotta",
            "book-cover-slate",
            "book-cover-sand",
        ];

        let added_timestamps = match ebook_db::init_database(std::path::Path::new("list.db")) {
            Ok(conn) => crate::handlers::load_added_timestamps(&conn),
            Err(_) => std::collections::HashMap::new(),
        };

        let sorted_books = sort_books_with_timestamps(books, sort_mode, &added_timestamps);

        for (i, (orig_idx, book_id, is_fav, book)) in sorted_books.into_iter().enumerate() {
            let style = styles[i % styles.len()];

            let cb_open = open_book.clone();
            let cb_del = delete_book.clone();
            let cb_fav = toggle_favorite.clone();
            let b_id = book_id;
            let fav_state = is_fav;

            let card = create_book_card(
                &book.title,
                &book.author,
                &format!("Глав: {}", book.chapters.len()),
                &book.cover,
                style,
                fav_state,
                Some(Rc::new(move || cb_open(orig_idx))),
                Some(Rc::new(move || cb_del(b_id))),
                Some(Rc::new(move || cb_fav(b_id))),
            );

            card.set_halign(gtk4::Align::Start);
            card.set_valign(gtk4::Align::Start);

            flow_box.insert(&card, -1);
        }

        content_box.append(&flow_box);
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
