use adw::prelude::*;
use adw::ApplicationWindow;
use ebook_parsers::{BookParser, EpubParser, Fb2Parser, ParsedBook, TxtParser};
use gtk4::{Button, Image, Label, ListBox, Orientation, PolicyType, ScrolledWindow, Widget};
use std::rc::Rc;

const MAIN_SIDEBAR_WIDTH: i32 = 210;
const SIDEBAR_RECENT_LIMIT: usize = 3;

const RECENT_BADGE_COLORS: [&str; 3] = [
    "#3b5249",
    "#b86b4b",
    "#5b6d8a",
];

#[derive(Clone)]
pub struct SidebarRecentBook {
    pub book_idx: usize,
    pub title: String,
    pub author: String,
    pub cover_bytes: Option<Vec<u8>>,
}

fn attach_css(css: &str) {
    let provider = gtk4::CssProvider::new();
    provider.load_from_string(css);
    if let Some(display) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn build_cover_widget(idx: usize, cover_bytes: Option<&[u8]>) -> Widget {
    let badge_color = RECENT_BADGE_COLORS[idx % RECENT_BADGE_COLORS.len()];
    let class_name = format!("recent-cover-{idx}");
    attach_css(&format!(
        ".{class_name} {{ background-color: {badge_color}; border-radius: 6px; min-width: 28px; min-height: 38px; }}"
    ));

    if let Some(bytes) = cover_bytes {
        if !bytes.is_empty() {
            let glib_bytes = gtk4::glib::Bytes::from(bytes);
            if let Ok(texture) = gtk4::gdk::Texture::from_bytes(&glib_bytes) {
                let frame = gtk4::Box::new(Orientation::Horizontal, 0);
                frame.set_size_request(28, 38);
                frame.set_halign(gtk4::Align::Start);
                frame.set_valign(gtk4::Align::Center);
                frame.set_overflow(gtk4::Overflow::Hidden);
                frame.add_css_class(&class_name);

                let picture = gtk4::Picture::for_paintable(&texture);
                picture.set_size_request(28, 38);
                picture.set_content_fit(gtk4::ContentFit::Cover);
                picture.set_can_shrink(true);

                frame.append(&picture);
                return frame.upcast();
            }
        }
    }

    let badge = gtk4::Box::new(Orientation::Horizontal, 0);
    badge.set_size_request(28, 38);
    badge.set_valign(gtk4::Align::Center);
    badge.set_halign(gtk4::Align::Start);
    badge.add_css_class(&class_name);

    let dot = Label::builder()
        .label("·")
        .halign(gtk4::Align::Center)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .vexpand(true)
        .css_classes(vec!["recent-book-dot".to_string()])
        .build();
    attach_css(".recent-book-dot { color: rgba(255, 255, 255, 0.85); font-size: 16px; font-weight: bold; }");
    badge.append(&dot);

    badge.upcast()
}

fn build_recent_section(
    recent_books: &[SidebarRecentBook],
    on_open_recent: Rc<dyn Fn(usize)>,
) -> gtk4::Box {
    let section_box = gtk4::Box::new(Orientation::Vertical, 8);
    section_box.set_margin_top(4);

    let header_label = Label::builder()
        .label("НЕДАВНО ОТКРЫТЫЕ")
        .halign(gtk4::Align::Start)
        .css_classes(vec!["dim-label".to_string(), "caption".to_string()])
        .build();
    section_box.append(&header_label);

    let items_box = gtk4::Box::new(Orientation::Vertical, 6);

    for (idx, item) in recent_books.iter().take(SIDEBAR_RECENT_LIMIT).enumerate() {
        let row_box = gtk4::Box::new(Orientation::Horizontal, 10);
        row_box.set_margin_top(2);
        row_box.set_margin_bottom(2);

        let cover_widget = build_cover_widget(idx, item.cover_bytes.as_deref());

        let meta_box = gtk4::Box::new(Orientation::Vertical, 1);
        meta_box.set_hexpand(true);
        meta_box.set_valign(gtk4::Align::Center);

        let title_label = Label::builder()
            .label(&item.title)
            .halign(gtk4::Align::Start)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .max_width_chars(18)
            .css_classes(vec!["caption".to_string()])
            .build();

        let author_label = Label::builder()
            .label(&item.author)
            .halign(gtk4::Align::Start)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .max_width_chars(20)
            .css_classes(vec!["caption".to_string(), "dim-label".to_string()])
            .build();

        meta_box.append(&title_label);
        meta_box.append(&author_label);

        row_box.append(&cover_widget);
        row_box.append(&meta_box);

        let item_btn = Button::builder()
            .child(&row_box)
            .css_classes(vec!["flat".to_string()])
            .halign(gtk4::Align::Fill)
            .build();

        let target_idx = item.book_idx;
        let open_cb = on_open_recent.clone();
        item_btn.connect_clicked(move |_| {
            open_cb(target_idx);
        });

        items_box.append(&item_btn);
    }

    section_box.append(&items_box);
    section_box
}

pub fn create_sidebar(
    sidebar_box: &gtk4::Box,
    window: &ApplicationWindow,
    books_count: usize,
    recent_count: usize,
    favorites_count: usize,
    read_count: usize,
    selected_nav_index: i32,
    recent_books: &[SidebarRecentBook],
    on_open_recent: Rc<dyn Fn(usize)>,
    on_book_added: Rc<dyn Fn((ParsedBook, std::path::PathBuf))>,
    on_nav: Rc<dyn Fn(&'static str)>,
) -> Widget {
    sidebar_box.set_size_request(MAIN_SIDEBAR_WIDTH, -1);
    sidebar_box.set_width_request(MAIN_SIDEBAR_WIDTH);
    sidebar_box.set_hexpand(false);
    sidebar_box.set_halign(gtk4::Align::Start);
    sidebar_box.add_css_class("sidebar");

    let top_bar = gtk4::Box::new(Orientation::Horizontal, 8);
    top_bar.set_margin_start(16);
    top_bar.set_margin_end(12);
    top_bar.set_margin_top(16);
    top_bar.set_margin_bottom(12);

    let app_title = Label::builder()
        .label("Casa-Bonita")
        .halign(gtk4::Align::Start)
        .hexpand(true)
        .css_classes(vec!["heading".to_string()])
        .build();

    {
        let gesture = gtk4::GestureClick::new();
        let nav_cb = on_nav.clone();
        gesture.connect_pressed(move |_, _, _, _| {
            nav_cb("home");
        });
        app_title.add_controller(gesture);
        app_title.set_cursor_from_name(Some("pointer"));
    }
    top_bar.append(&app_title);

    let toggle_sidebar_btn = Button::builder()
        .icon_name("sidebar-show-symbolic")
        .tooltip_text("Свернуть панель")
        .css_classes(vec!["flat".to_string()])
        .build();

    let sidebar_box_clone = sidebar_box.clone();
    toggle_sidebar_btn.connect_clicked(move |_| {
        let is_visible = sidebar_box_clone.is_visible();
        sidebar_box_clone.set_visible(!is_visible);
    });
    top_bar.append(&toggle_sidebar_btn);
    sidebar_box.append(&top_bar);

    let content_vbox = gtk4::Box::new(Orientation::Vertical, 12);
    content_vbox.set_margin_start(16);
    content_vbox.set_margin_end(16);
    content_vbox.set_margin_bottom(16);

    let lib_label = Label::builder()
        .label("МОЯ БИБЛИОТЕКА")
        .halign(gtk4::Align::Start)
        .css_classes(vec!["dim-label".to_string(), "caption".to_string()])
        .margin_top(8)
        .build();
    content_vbox.append(&lib_label);

    let nav_list = ListBox::new();
    nav_list.set_css_classes(&["navigation-sidebar"]);
    nav_list.set_selection_mode(gtk4::SelectionMode::Single);

    let icon_bytes = include_bytes!("../../../assets/icons/book_open.png");
    let glib_bytes = gtk4::glib::Bytes::from(icon_bytes);
    let icon_widget: Widget = if let Ok(texture) = gtk4::gdk::Texture::from_bytes(&glib_bytes) {
        let img = Image::from_paintable(Some(&texture));
        img.set_pixel_size(16);
        img.set_halign(gtk4::Align::Center);
        img.set_valign(gtk4::Align::Center);
        img.upcast()
    } else {
        let fallback = Image::from_icon_name("view-paged-symbolic");
        fallback.set_pixel_size(16);
        fallback.upcast()
    };

    let row_all = adw::ActionRow::builder()
        .title("Все книги")
        .subtitle(&books_count.to_string())
        .activatable(true)
        .build();
    row_all.add_prefix(&icon_widget);

    let row_recent = adw::ActionRow::builder()
        .title("Недавно открытые")
        .subtitle(&recent_count.to_string())
        .activatable(true)
        .build();
    row_recent.add_prefix(&Image::from_icon_name("document-open-recent-symbolic"));

    let row_fav = adw::ActionRow::builder()
        .title("Избранное")
        .subtitle(&favorites_count.to_string())
        .activatable(true)
        .build();
    row_fav.add_prefix(&Image::from_icon_name("starred-symbolic"));

    let row_read = adw::ActionRow::builder()
        .title("Прочитано")
        .subtitle(&read_count.to_string())
        .activatable(true)
        .build();
    row_read.add_prefix(&Image::from_icon_name("object-select-symbolic"));

    nav_list.append(&row_all);
    nav_list.append(&row_recent);
    nav_list.append(&row_fav);
    nav_list.append(&row_read);

    {
        let nav_cb = on_nav.clone();
        let nav_list_for_cb = nav_list.clone();
        nav_list.connect_row_activated(move |_, row| {
            let id = match row.index() {
                0 => "all",
                1 => "recent",
                2 => "favorite",
                3 => "read",
                _ => return,
            };
            nav_cb(id);
        });

        if let Some(row) = nav_list_for_cb.row_at_index(selected_nav_index) {
            nav_list_for_cb.select_row(Some(&row));
        }
    }

    content_vbox.append(&nav_list);

    if !recent_books.is_empty() {
        let separator = gtk4::Separator::new(Orientation::Horizontal);
        separator.set_margin_top(4);
        separator.set_margin_bottom(4);
        content_vbox.append(&separator);

        let recent_section = build_recent_section(recent_books, on_open_recent);
        content_vbox.append(&recent_section);
    }

    let spacer = gtk4::Box::new(Orientation::Vertical, 0);
    spacer.set_vexpand(true);
    content_vbox.append(&spacer);

    let add_btn = Button::builder()
        .label("+ Добавить книгу")
        .css_classes(vec!["suggested-action".to_string(), "pill".to_string()])
        .build();
    let window_ref = window.clone();
    let cb_add = on_book_added;
    add_btn.connect_clicked(move |_| {
        let dialog = gtk4::FileDialog::builder()
            .title("Выберите книгу для импорта")
            .build();

        let win_clone = window_ref.clone();
        let cb_inner = cb_add.clone();

        dialog.open(
            Some(&win_clone),
            None::<&gtk4::gio::Cancellable>,
            move |result| {
                if let Ok(file) = result {
                    if let Some(path) = file.path() {
                        let txt_parser = TxtParser::new();
                        let fb2_parser = Fb2Parser::new();
                        let epub_parser = EpubParser::new();

                        let parsed_book = if epub_parser.can_parse(&path) {
                            epub_parser.parse(&path)
                        } else if fb2_parser.can_parse(&path) {
                            fb2_parser.parse(&path)
                        } else if txt_parser.can_parse(&path) {
                            txt_parser.parse(&path)
                        } else {
                            eprintln!("Неподдерживаемый формат файла: {}", path.display());
                            return;
                        };

                        match parsed_book {
                            Ok(book) => {
                                println!(
                                    "Успешно загружена книга: {} — {}",
                                    book.author, book.title
                                );
                                cb_inner((book, path));
                            }
                            Err(err) => {
                                eprintln!("Ошибка разбора книги: {err}");
                            }
                        }
                    }
                }
            },
        );
    });

    content_vbox.append(&add_btn);

    let formats_label = Label::builder()
        .label("EPUB, FB2, TXT")
        .halign(gtk4::Align::Center)
        .css_classes(vec!["caption".to_string(), "dim-label".to_string()])
        .build();
    content_vbox.append(&formats_label);

    let stats_text = format!("{} книг · хранятся на устройстве", books_count);
    let stats_label = Label::builder()
        .label(&stats_text)
        .halign(gtk4::Align::Center)
        .css_classes(vec!["caption".to_string(), "dim-label".to_string()])
        .margin_top(4)
        .build();
    content_vbox.append(&stats_label);

    let scrolled_sidebar = ScrolledWindow::builder()
        .child(&content_vbox)
        .hscrollbar_policy(PolicyType::Never)
        .vexpand(true)
        .build();

    sidebar_box.append(&scrolled_sidebar);
    sidebar_box.clone().upcast()
}
