use crate::filters::{create_sort_filter_dropdown, sort_books_with_timestamps, SortMode};
use adw::prelude::*;
use ebook_parsers::ParsedBook;
use gtk4::{
    Box, Button, Label, Orientation, PolicyType, ProgressBar, ScrolledWindow,
    Widget,
};
use std::rc::Rc;

const CARD_W: i32 = 220;
const CARD_H: i32 = 310;

fn create_cover_widget_sized(
    cover_bytes: &Option<Vec<u8>>,
    title: &str,
    fallback_css: &str,
    width: i32,
    height: i32,
) -> Widget {
    let frame = Box::new(Orientation::Vertical, 0);
    frame.set_size_request(width, height);
    frame.set_width_request(width);
    frame.set_height_request(height);
    frame.set_hexpand(false);
    frame.set_vexpand(false);
    frame.set_halign(gtk4::Align::Center);
    frame.set_valign(gtk4::Align::Center);
    frame.set_overflow(gtk4::Overflow::Hidden);

    if let Some(bytes) = cover_bytes {
        let glib_bytes = gtk4::glib::Bytes::from(bytes);
        if let Ok(texture) = gtk4::gdk::Texture::from_bytes(&glib_bytes) {
            let pic = gtk4::Picture::builder()
                .paintable(&texture)
                .can_shrink(true)
                .content_fit(gtk4::ContentFit::Contain)
                .build();

            let pic_container = gtk4::ScrolledWindow::builder()
                .hscrollbar_policy(gtk4::PolicyType::Never)
                .vscrollbar_policy(gtk4::PolicyType::Never)
                .width_request(width)
                .height_request(height)
                .child(&pic)
                .build();

            frame.append(&pic_container);
            return frame.upcast();
        }
    }

    frame.add_css_class(fallback_css);
    let cover_label = Label::builder()
        .label(title)
        .wrap(true)
        .wrap_mode(gtk4::pango::WrapMode::WordChar)
        .max_width_chars(12)
        .justify(gtk4::Justification::Center)
        .halign(gtk4::Align::Center)
        .valign(gtk4::Align::Center)
        .vexpand(true)
        .margin_start(8)
        .margin_end(8)
        .build();
    frame.append(&cover_label);
    frame.upcast()
}

fn create_cover_widget(
    cover_bytes: &Option<Vec<u8>>,
    title: &str,
    fallback_css: &str,
) -> Widget {
    create_cover_widget_sized(cover_bytes, title, fallback_css, CARD_W, CARD_H)
}

pub fn create_library_view<F, D, T, S>(
    books: &[(i64, bool, ParsedBook)],
    active_book_progress: Option<(f64, i32)>,
    active_book_idx: usize,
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

    let welcome_box = Box::new(Orientation::Vertical, 6);
    let title_label = Label::builder()
        .label("Хорошего чтения")
        .halign(gtk4::Align::Start)
        .css_classes(vec!["title-1".to_string()])
        .build();
    let subtitle_label = Label::builder()
        .label("Ваша следующая история уже здесь.")
        .halign(gtk4::Align::Start)
        .css_classes(vec!["dim-label".to_string()])
        .build();

    welcome_box.append(&title_label);
    welcome_box.append(&subtitle_label);
    content_box.append(&welcome_box);

    if let Some((_, _, book)) = books.get(active_book_idx) {
        let cb_banner = open_book.clone();
        let idx = active_book_idx;
        let banner = create_reading_banner(
            book,
            active_book_progress,
            Rc::new(move || {
                cb_banner(idx);
            }),
        );
        content_box.append(&banner);
    } else if let Some((_, _, first_book)) = books.first() {
        let cb_banner = open_book.clone();
        let banner = create_reading_banner(
            first_book,
            active_book_progress,
            Rc::new(move || {
                cb_banner(0);
            }),
        );
        content_box.append(&banner);
    }

    let shelf_section = create_shelf_section(
        books,
        sort_mode,
        open_book,
        delete_book,
        toggle_favorite,
        sort_change,
    );
    content_box.append(&shelf_section);

    let bottom_spacer = Box::new(Orientation::Vertical, 0);
    bottom_spacer.set_vexpand(true);
    content_box.append(&bottom_spacer);

    let footer_box = create_footer_bar(books.len());
    content_box.append(&footer_box);

    scrolled.set_child(Some(&content_box));
    scrolled.upcast()
}

pub(crate) fn create_reading_banner(
    book: &ParsedBook,
    progress_opt: Option<(f64, i32)>,
    on_open_book: Rc<dyn Fn()>,
) -> Widget {
    let banner_box = Box::new(Orientation::Horizontal, 24);
    banner_box.set_margin_top(4);
    banner_box.set_margin_bottom(6);
    banner_box.set_size_request(-1, 156);
    banner_box.add_css_class("reading-banner");
    banner_box.set_valign(gtk4::Align::Center);

    let cover_widget = create_cover_widget_sized(
        &book.cover,
        &book.title,
        "book-cover-green",
        88,
        124,
    );
    cover_widget.set_margin_start(22);
    cover_widget.set_margin_top(16);
    cover_widget.set_margin_bottom(16);
    banner_box.append(&cover_widget);

    let info_box = Box::new(Orientation::Vertical, 4);
    info_box.set_valign(gtk4::Align::Center);
    info_box.set_hexpand(true);

    let status_tag = Label::builder()
        .label("СЕЙЧАС ЧИТАЕТЕ")
        .halign(gtk4::Align::Start)
        .css_classes(vec!["caption".to_string(), "dim-label".to_string()])
        .build();

    let book_title = Label::builder()
        .label(&book.title)
        .halign(gtk4::Align::Start)
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .css_classes(vec!["title-2".to_string()])
        .build();

    let author_label = Label::builder()
        .label(&book.author)
        .halign(gtk4::Align::Start)
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .css_classes(vec!["dim-label".to_string()])
        .build();

    let (percentage_fraction, progress_text) = if let Some((perc, ch)) = progress_opt {
        let display_ch = (ch as usize + 1).min(book.chapters.len());
        (
            perc / 100.0,
            format!("Глава {} · {:.0}% прочитано", display_ch, perc),
        )
    } else {
        (0.0, "Не начато".to_string())
    };

    let progress_bar = ProgressBar::builder()
        .fraction(percentage_fraction)
        .halign(gtk4::Align::Start)
        .hexpand(false)
        .width_request(340)
        .margin_top(8)
        .css_classes(vec!["reading-progress".to_string()])
        .build();

    let progress_label = Label::builder()
        .label(&progress_text)
        .halign(gtk4::Align::Start)
        .css_classes(vec!["caption".to_string(), "dim-label".to_string()])
        .margin_top(2)
        .build();

    info_box.append(&status_tag);
    info_box.append(&book_title);
    info_box.append(&author_label);
    info_box.append(&progress_bar);
    info_box.append(&progress_label);
    banner_box.append(&info_box);

    let action_box = Box::new(Orientation::Vertical, 4);
    action_box.set_valign(gtk4::Align::Center);
    action_box.set_margin_end(24);

    let prompt_label = Label::builder()
        .label("Хорошая книга ждёт.\nПродолжим с того же места?")
        .halign(gtk4::Align::Start)
        .justify(gtk4::Justification::Left)
        .css_classes(vec!["reading-banner-prompt".to_string()])
        .margin_bottom(8)
        .build();

    let continue_btn = Button::builder()
        .label("Продолжить чтение  →")
        .css_classes(vec![
            "suggested-action".to_string(),
            "reading-banner-btn".to_string(),
        ])
        .halign(gtk4::Align::Start)
        .build();

    continue_btn.connect_clicked(move |_| {
        on_open_book();
    });

    let hint_label = Label::builder()
        .label("Ваше место сохранено автоматически")
        .css_classes(vec!["caption".to_string(), "dim-label".to_string()])
        .margin_top(4)
        .halign(gtk4::Align::Start)
        .build();

    action_box.append(&prompt_label);
    action_box.append(&continue_btn);
    action_box.append(&hint_label);
    banner_box.append(&action_box);

    banner_box.upcast()
}

fn create_shelf_section(
    books: &[(i64, bool, ParsedBook)],
    sort_mode: SortMode,
    on_open_book: Rc<dyn Fn(usize)>,
    on_delete_book: Rc<dyn Fn(i64)>,
    on_toggle_favorite: Rc<dyn Fn(i64)>,
    on_sort_change: Rc<dyn Fn(SortMode)>,
) -> Widget {
    let section_box = Box::new(Orientation::Vertical, 16);

    let header_box = Box::new(Orientation::Horizontal, 12);
    header_box.set_valign(gtk4::Align::Center);

    let shelf_title = Label::builder()
        .label("Последние книги")
        .halign(gtk4::Align::Start)
        .css_classes(vec!["title-3".to_string()])
        .build();

    let header_spacer = Box::new(Orientation::Horizontal, 0);
    header_spacer.set_hexpand(true);

    let sort_dropdown = create_sort_filter_dropdown(sort_mode, move |new_mode| {
        on_sort_change(new_mode);
    });

    header_box.append(&shelf_title);
    header_box.append(&header_spacer);
    header_box.append(&sort_dropdown);
    section_box.append(&header_box);

    let books_grid = Box::new(Orientation::Horizontal, 20);
    books_grid.set_halign(gtk4::Align::Start);

    if books.is_empty() {
        let empty_lbl = Label::builder()
            .label("Пока нет добавленных книг")
            .css_classes(vec!["dim-label".to_string()])
            .build();
        books_grid.append(&empty_lbl);
    } else {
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
        let recent_books = sorted_books.into_iter().take(4);

        for (i, (orig_idx, book_id, is_fav, book)) in recent_books.enumerate() {
            let style = styles[i % styles.len()];
            let cb_open = on_open_book.clone();
            let cb_del = on_delete_book.clone();
            let cb_fav = on_toggle_favorite.clone();
            let b_id = book_id;
            let fav_state = is_fav;
            let card = create_book_card(
                &book.title,
                &book.author,
                &format!("Глав: {}", book.chapters.len()),
                &book.cover,
                style,
                fav_state,
                Some(Rc::new(move || {
                    cb_open(orig_idx);
                })),
                Some(Rc::new(move || {
                    cb_del(b_id);
                })),
                Some(Rc::new(move || {
                    cb_fav(b_id);
                })),
            );
            books_grid.append(&card);
        }
    }

    section_box.append(&books_grid);
    section_box.upcast()
}

pub(crate) fn create_book_card(
    title: &str,
    author: &str,
    progress: &str,
    cover_bytes: &Option<Vec<u8>>,
    cover_css: &str,
    is_favorite: bool,
    on_click: Option<Rc<dyn Fn()>>,
    on_delete: Option<Rc<dyn Fn()>>,
    on_toggle_favorite: Option<Rc<dyn Fn()>>,
) -> Widget {
    let card_box = Box::new(Orientation::Vertical, 6);
    card_box.add_css_class("book-card");
    card_box.set_size_request(CARD_W, -1);
    card_box.set_width_request(CARD_W);
    card_box.set_hexpand(false);
    card_box.set_vexpand(false);
    card_box.set_halign(gtk4::Align::Start);
    card_box.set_valign(gtk4::Align::Start);

    let cover_widget = create_cover_widget(cover_bytes, title, cover_css);

    let overlay = gtk4::Overlay::new();
    overlay.set_child(Some(&cover_widget));
    overlay.set_size_request(CARD_W, CARD_H);
    overlay.set_width_request(CARD_W);
    overlay.set_height_request(CARD_H);
    overlay.set_hexpand(false);
    overlay.set_vexpand(false);
    overlay.set_halign(gtk4::Align::Center);
    overlay.set_valign(gtk4::Align::Start);

    let mut hover_only_buttons: Vec<Button> = Vec::new();

    if let Some(fav_cb) = on_toggle_favorite {
        let icon_name = if is_favorite {
            "starred-symbolic"
        } else {
            "non-starred-symbolic"
        };
        let tooltip = if is_favorite {
            "Убрать из избранного"
        } else {
            "Добавить в избранное"
        };

        let fav_btn = Button::builder()
            .icon_name(icon_name)
            .css_classes(vec![
                "circular".to_string(),
                "flat".to_string(),
                "book-action-btn".to_string(),
            ])
            .halign(gtk4::Align::Start)
            .valign(gtk4::Align::Start)
            .margin_top(8)
            .margin_start(8)
            .visible(true)
            .tooltip_text(tooltip)
            .build();

        let fav_gesture = gtk4::GestureClick::new();
        fav_gesture.set_button(1);
        let cb_fav = fav_cb.clone();
        fav_gesture.connect_pressed(move |gesture, _, _, _| {
            cb_fav();
            gesture.set_state(gtk4::EventSequenceState::Claimed);
        });
        fav_btn.add_controller(fav_gesture);
        fav_btn.connect_clicked(move |_| {});

        overlay.add_overlay(&fav_btn);

        if !is_favorite {
            fav_btn.set_visible(false);
            hover_only_buttons.push(fav_btn);
        }
    }

    if let Some(del_cb) = on_delete {
        let delete_btn = Button::builder()
            .icon_name("user-trash-symbolic")
            .css_classes(vec![
                "circular".to_string(),
                "flat".to_string(),
                "book-action-btn".to_string(),
            ])
            .halign(gtk4::Align::End)
            .valign(gtk4::Align::Start)
            .margin_top(8)
            .margin_end(8)
            .visible(false)
            .tooltip_text("Удалить книгу")
            .build();

        let delete_gesture = gtk4::GestureClick::new();
        delete_gesture.set_button(1);
        let cb_del = del_cb.clone();
        delete_gesture.connect_pressed(move |gesture, _, _, _| {
            cb_del();
            gesture.set_state(gtk4::EventSequenceState::Claimed);
        });
        delete_btn.add_controller(delete_gesture);
        delete_btn.connect_clicked(move |_| {});

        overlay.add_overlay(&delete_btn);
        hover_only_buttons.push(delete_btn);
    }

    if !hover_only_buttons.is_empty() {
        let motion = gtk4::EventControllerMotion::new();
        let btns_enter = hover_only_buttons.clone();
        motion.connect_enter(move |_, _, _| {
            for btn in &btns_enter {
                btn.set_visible(true);
            }
        });
        let btns_leave = hover_only_buttons;
        motion.connect_leave(move |_| {
            for btn in &btns_leave {
                btn.set_visible(false);
            }
        });
        overlay.add_controller(motion);
    }

    card_box.append(&overlay);

    let t_label = Label::builder()
        .label(title)
        .halign(gtk4::Align::Center)
        .width_request(CARD_W)
        .max_width_chars(14)
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .css_classes(vec!["heading".to_string()])
        .build();

    let a_label = Label::builder()
        .label(author)
        .halign(gtk4::Align::Center)
        .width_request(CARD_W)
        .max_width_chars(14)
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .css_classes(vec!["dim-label".to_string(), "caption".to_string()])
        .build();

    let p_label = Label::builder()
        .label(progress)
        .halign(gtk4::Align::Center)
        .width_request(CARD_W)
        .max_width_chars(14)
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .css_classes(vec!["caption".to_string(), "dim-label".to_string()])
        .build();

    card_box.append(&t_label);
    card_box.append(&a_label);
    card_box.append(&p_label);

    if let Some(cb) = on_click {
        let click_gesture = gtk4::GestureClick::new();
        click_gesture.connect_pressed(move |_, _, _, _| {
            cb();
        });
        card_box.add_controller(click_gesture);
    }

    card_box.upcast()
}

fn create_footer_bar(count: usize) -> Widget {
    let footer_box = Box::new(Orientation::Horizontal, 12);
    footer_box.set_margin_top(12);

    let offline_hint = Label::builder()
        .label("Все книги доступны офлайн")
        .halign(gtk4::Align::Start)
        .hexpand(true)
        .css_classes(vec!["caption".to_string(), "dim-label".to_string()])
        .build();

    let shown_count = Label::builder()
        .label(&format!("Доступно книг на устройстве: {}", count))
        .halign(gtk4::Align::End)
        .css_classes(vec!["caption".to_string(), "dim-label".to_string()])
        .build();

    footer_box.append(&offline_hint);
    footer_box.append(&shown_count);

    footer_box.upcast()
}
