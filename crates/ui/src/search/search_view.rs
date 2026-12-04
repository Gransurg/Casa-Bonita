use crate::views::create_book_card;
use adw::prelude::*;
use ebook_parsers::ParsedBook;
use gtk4::{Box, FlowBox, Label, Orientation, PolicyType, ScrolledWindow, Widget};
use std::rc::Rc;

pub fn create_search_view<F, D, T>(
    books: &[(i64, bool, ParsedBook)],
    query: &str,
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
        .label(&format!("Результаты поиска: «{}»", query))
        .halign(gtk4::Align::Start)
        .css_classes(vec!["title-1".to_string()])
        .build();
    
    let subtitle_text = format!("Найдено книг: {}", books.len());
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
            .label("По вашему запросу ничего не найдено")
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

            card.set_halign(gtk4::Align::Start);
            card.set_valign(gtk4::Align::Start);

            flow_box.insert(&card, -1);
        }

        content_box.append(&flow_box);
    }

    scrolled.set_child(Some(&content_box));
    scrolled.upcast()
}
