use crate::views::create_book_card;
use adw::prelude::*;
use ebook_parsers::ParsedBook;
use gtk4::{Box, Grid, Label, Orientation, PolicyType, ScrolledWindow, Widget};
use std::rc::Rc;

pub fn create_all_books_view<F, D, T>(
    books: &[(i64, bool, ParsedBook)],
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

    let header_box = Box::new(Orientation::Vertical, 6);
    let title_label = Label::builder()
        .label("Все книги")
        .halign(gtk4::Align::Start)
        .css_classes(vec!["title-1".to_string()])
        .build();
    let subtitle_label = Label::builder()
        .label(format!("Всего в библиотеке: {}", books.len()))
        .halign(gtk4::Align::Start)
        .css_classes(vec!["dim-label".to_string()])
        .build();
    header_box.append(&title_label);
    header_box.append(&subtitle_label);
    content_box.append(&header_box);

    if books.is_empty() {
        let empty_lbl = Label::builder()
            .label("Пока нет добавленных книг")
            .halign(gtk4::Align::Start)
            .css_classes(vec!["dim-label".to_string()])
            .margin_top(24)
            .build();
        content_box.append(&empty_lbl);
    } else {
        let grid = Grid::builder()
            .column_spacing(18)
            .row_spacing(24)
            .column_homogeneous(true)
            .halign(gtk4::Align::Start)
            .build();

        let styles = [
            "book-cover-green",
            "book-cover-terracotta",
            "book-cover-slate",
            "book-cover-sand",
        ];
        let columns: usize = 5;

        for (i, (book_id, is_fav, book)) in books.iter().enumerate() {
            let style = styles[i % styles.len()];
            let cb_open = open_book.clone();
            let cb_del = delete_book.clone();
            let cb_fav = toggle_favorite.clone();
            let b_id = *book_id;
            let fav_state = *is_fav;
            let idx = i;

            let card = create_book_card(
                &book.title,
                &book.author,
                &format!("Глав: {}", book.chapters.len()),
                &book.cover,
                style,
                fav_state,
                Some(Rc::new(move || cb_open(idx))),
                Some(Rc::new(move || cb_del(b_id))),
                Some(Rc::new(move || cb_fav(b_id))),
            );

            let row = (i / columns) as i32;
            let col = (i % columns) as i32;
            grid.attach(&card, col, row, 1, 1);
        }

        content_box.append(&grid);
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
