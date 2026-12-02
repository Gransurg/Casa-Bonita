use adw::prelude::*;
use ebook_parsers::ParsedBook;
use gtk4::{
    Box, Button, Label, Orientation, PolicyType, ProgressBar, ScrolledWindow,
    Widget,
};
use std::rc::Rc;

const CARD_W: i32 = 240;
const CARD_H: i32 = 340;
const COVER_W: i32 = (CARD_W * 3) / 4;
const COVER_H: i32 = (CARD_H * 3) / 4;

fn create_cover_widget(
    cover_bytes: &Option<Vec<u8>>,
    title: &str,
    fallback_css: &str,
) -> Widget {
    let mut rendered_image = false;
    
    // if let Some(bytes) = cover_bytes {
    //     let glib_bytes = gtk4::glib::Bytes::from(bytes);
    //     if let Ok(texture) = gtk4::gdk::Texture::from_bytes(&glib_bytes) {
    //         let img = gtk4::Image::from_paintable(Some(&texture));
    //         img.set_size_request(CARD_W, CARD_H);
    //         img.set_pixel_size(CARD_W);
    //         img.set_hexpand(false);
    //         img.set_vexpand(false);
    //         img.set_halign(gtk4::Align::Center);
    //         img.set_valign(gtk4::Align::Center);
    //         rendered_image = true;
    //         return img.upcast();
    //     }
    // }
    if let Some(bytes) = cover_bytes {
        let glib_bytes = gtk4::glib::Bytes::from(bytes);
        if let Ok(texture) = gtk4::gdk::Texture::from_bytes(&glib_bytes) {
            let pic = gtk4::Picture::builder()
                .paintable(&texture)
                .width_request(COVER_W)
                .height_request(COVER_H)
                .hexpand(false)
                .vexpand(false)
                .halign(gtk4::Align::Center)
                .valign(gtk4::Align::Center)
                .can_shrink(true)
                .content_fit(gtk4::ContentFit::Contain)
                .build();
            return pic.upcast();
        }
    }

    if !rendered_image {
        let cover = Box::new(Orientation::Vertical, 0);
        cover.set_size_request(CARD_W, CARD_H);
        cover.set_hexpand(false);
        cover.set_vexpand(false);
        cover.set_halign(gtk4::Align::Center);
        cover.set_valign(gtk4::Align::Center);
        cover.add_css_class(fallback_css);
        cover.set_overflow(gtk4::Overflow::Hidden);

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
        cover.append(&cover_label);
        return cover.upcast();
    }

    Box::new(Orientation::Vertical, 0).upcast()
}

pub fn create_library_view<F, D, T>(
    books: &[(i64, bool, ParsedBook)],
    active_book_progress: Option<(f64, i32)>,
    active_book_idx: usize,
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

    let shelf_section = create_shelf_section(books, open_book, delete_book, toggle_favorite);
    content_box.append(&shelf_section);

    let bottom_spacer = Box::new(Orientation::Vertical, 0);
    bottom_spacer.set_vexpand(true);
    content_box.append(&bottom_spacer);

    let footer_box = create_footer_bar(books.len());
    content_box.append(&footer_box);

    scrolled.set_child(Some(&content_box));
    scrolled.upcast()
}

fn create_reading_banner(
    book: &ParsedBook,
    progress_opt: Option<(f64, i32)>,
    on_open_book: Rc<dyn Fn()>,
) -> Widget {
    let banner_box = Box::new(Orientation::Horizontal, 24);
    banner_box.set_margin_top(4);
    banner_box.set_margin_bottom(4);
    banner_box.set_size_request(-1, 140);
    banner_box.add_css_class("reading-banner");
    banner_box.set_valign(gtk4::Align::Center);

    let cover_widget = create_cover_widget(
        &book.cover,
        &book.title,
        "book-cover-green",
    );
    cover_widget.set_size_request(90, 126);
    cover_widget.set_margin_start(20);
    cover_widget.set_margin_top(16);
    cover_widget.set_margin_bottom(16);
    banner_box.append(&cover_widget);

    let info_box = Box::new(Orientation::Vertical, 6);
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
            format!("Глава {} из {} · {:.1}%", display_ch, book.chapters.len(), perc),
        )
    } else {
        (
            0.0,
            format!("Глав: {} · Не начато", book.chapters.len()),
        )
    };

    let progress_bar = ProgressBar::builder()
        .fraction(percentage_fraction)
        .margin_top(8)
        .margin_end(48)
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

    let action_box = Box::new(Orientation::Vertical, 0);
    action_box.set_valign(gtk4::Align::Center);
    action_box.set_margin_end(24);

    let continue_btn = Button::builder()
        .label("Продолжить чтение  →")
        .css_classes(vec!["suggested-action".to_string(), "pill".to_string()])
        .build();

    continue_btn.connect_clicked(move |_| {
        on_open_book();
    });

    let hint_label = Label::builder()
        .label("Место сохранено автоматически")
        .css_classes(vec!["caption".to_string(), "dim-label".to_string()])
        .margin_top(8)
        .halign(gtk4::Align::End)
        .build();

    action_box.append(&continue_btn);
    action_box.append(&hint_label);
    banner_box.append(&action_box);

    banner_box.upcast()
}

fn create_shelf_section(
    books: &[(i64, bool, ParsedBook)],
    on_open_book: Rc<dyn Fn(usize)>,
    on_delete_book: Rc<dyn Fn(i64)>,
    on_toggle_favorite: Rc<dyn Fn(i64)>,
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

    header_box.append(&shelf_title);
    header_box.append(&header_spacer);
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

        let recent_books = books.iter().take(4);

        for (i, (book_id, is_fav, book)) in recent_books.enumerate() {
            let style = styles[i % styles.len()];
            let cb_open = on_open_book.clone();
            let cb_del = on_delete_book.clone();
            let cb_fav = on_toggle_favorite.clone();
            let b_id = *book_id;
            let fav_state = *is_fav;
            let card = create_book_card(
                &book.title,
                &book.author,
                &format!("Глав: {}", book.chapters.len()),
                &book.cover,
                style,
                fav_state,
                Some(Rc::new(move || {
                    cb_open(i);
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
                "osd".to_string(),
            ])
            .halign(gtk4::Align::End)
            .valign(gtk4::Align::Start)
            .margin_top(6)
            .margin_end(6)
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
        .max_width_chars(14)
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .css_classes(vec!["heading".to_string()])
        .build();

    let a_label = Label::builder()
        .label(author)
        .halign(gtk4::Align::Center)
        .max_width_chars(14)
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .css_classes(vec!["dim-label".to_string(), "caption".to_string()])
        .build();

    let p_label = Label::builder()
        .label(progress)
        .halign(gtk4::Align::Center)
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
