use adw::prelude::*;
use adw::ApplicationWindow;
use ebook_parsers::{BookParser, EpubParser, Fb2Parser, ParsedBook, TxtParser};
use gtk4::{Button, Image, Label, ListBox, Orientation, PolicyType, ScrolledWindow, Widget};
use std::rc::Rc;

const MAIN_SIDEBAR_WIDTH: i32 = 210;

pub fn create_sidebar(
    sidebar_box: &gtk4::Box,
    window: &ApplicationWindow,
    books_count: usize,
    recent_count: usize,
    favorites_count: usize,
    read_count: usize,
    selected_nav_index: i32,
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
