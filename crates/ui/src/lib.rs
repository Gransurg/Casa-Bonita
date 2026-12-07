mod all_books_view;
mod pagination;
pub mod reader_zone;
pub mod notes;
pub mod search;
pub mod setting;
mod sidebar;
mod views;
mod regauth;

use adw::prelude::*;
use adw::{Application, ApplicationWindow, HeaderBar};
use regauth::{create_auth_view, create_register_view};
use ebook_parsers::BookParser;
use gtk4::gdk::Display;
use gtk4::{Button, CssProvider, Image, Label, Orientation, Popover, SearchEntry, Stack, Widget};
use std::cell::RefCell;
use std::rc::Rc;
use views::create_library_view;

pub fn run_app() -> adw::glib::ExitCode {
    let app = Application::builder()
        .application_id("com.github.Gransurg.Casa-Bonita")
        .build();

    app.connect_startup(|_| load_css());

    app.connect_activate(|app| {
        build_ui(app);
    });

    app.run()
}

fn load_css() {
    let provider = CssProvider::new();
    provider.load_from_string(include_str!("../../../assets/styles/style.css"));

    if let Some(display) = Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn apply_global_appearance(
    window: &ApplicationWindow,
    dynamic_provider: &CssProvider,
    settings: &setting::AppearanceSettings,
) {
    for cls in ["app-theme-light", "app-theme-sepia", "app-theme-dark"] {
        window.remove_css_class(cls);
    }
    window.add_css_class(settings.theme.app_css_class());

    let css = format!(
        "* {{ font-family: \"{}\"; }}\n\
         window, .body, label {{ font-size: {}px; }}",
        settings.font_family.replace('"', ""),
        settings.font_size_px
    );
    dynamic_provider.load_from_string(&css);
}

fn build_ui(app: &Application) {
    let window = ApplicationWindow::builder()
        .application(app)
        .default_width(1200)
        .default_height(750)
        .title("Casa-Bonita")
        .build();

    let appearance_state = Rc::new(RefCell::new(setting::load_appearance_settings()));

    let saved_email = setting::settings_storage::load_session();
    let is_logged_in = saved_email.is_some();
    let initial_display_name = saved_email
        .as_ref()
        .map(|email| email.split('@').next().unwrap_or(email).to_string())
        .unwrap_or_else(|| "Гость".to_string());

    let dynamic_css_provider = CssProvider::new();
    if let Some(display) = Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &dynamic_css_provider,
            gtk4::STYLE_PROVIDER_PRIORITY_USER,
        );
    }

    apply_global_appearance(&window, &dynamic_css_provider, &appearance_state.borrow());

    let root_box = gtk4::Box::new(Orientation::Horizontal, 0);

    let db_path = std::path::Path::new("list.db");
    let db_conn = match ebook_db::init_database(db_path) {
        Ok(conn) => {
            println!("База данных успешно инициализирована: {}", db_path.display());
            Rc::new(RefCell::new(conn))
        }
        Err(err) => {
            eprintln!("Ошибка инициализации базы данных: {err}");
            std::process::exit(1);
        }
    };

    let sidebar_container = gtk4::Box::new(Orientation::Vertical, 0);
    sidebar_container.set_visible(is_logged_in);
    root_box.append(&sidebar_container);

    let main_area = gtk4::Box::new(Orientation::Vertical, 0);
    main_area.set_hexpand(true);

    let views_stack = Stack::new();
    views_stack.set_vexpand(true);

    let refresh_reader_cell: Rc<RefCell<Option<Rc<dyn Fn()>>>> =
        Rc::new(RefCell::new(None));
    let active_reader_jump: Rc<RefCell<Option<(i64, Rc<dyn Fn(usize, usize, Option<String>)>)>>> =
        Rc::new(RefCell::new(None));
    let search_query: Rc<RefCell<String>> = Rc::new(RefCell::new(String::new()));
    let refresh_search_cell: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));

    let (header_bar, account_label, bookmarks_btn) = create_header_bar(
        &window,
        &dynamic_css_provider,
        appearance_state.clone(),
        sidebar_container.upcast_ref::<Widget>(),
        &views_stack,
        &sidebar_container,
        refresh_reader_cell.clone(),
        search_query.clone(),
        refresh_search_cell.clone(),
        &initial_display_name,
    );
    main_area.append(&header_bar);

    let conn_for_books = db_conn.clone();
    let load_books_from_db = move || -> Vec<(i64, bool, ebook_parsers::ParsedBook)> {
        let conn = conn_for_books.borrow();
        let mut stmt = conn
            .prepare("SELECT book_id, last_position, percentage FROM reading_progress")
            .unwrap();
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, f64>(2)?,
                ))
            })
            .unwrap();

        for r in rows {
            println!("DEBUG DB PROGRESS: {:?}", r);
        }

        match ebook_db::BookRepository::get_all_books(&conn) {
            Ok(book_models) => {
                let mut parsed_books = Vec::new();
                for m in book_models {
                    let file_path_str = m.file_path.to_string_lossy();
                    let (book_id, is_fav_int): (i64, i64) = match conn.query_row(
                        "SELECT id, is_favorite FROM books WHERE file_path = ?1",
                        rusqlite::params![file_path_str.as_ref()],
                        |row| Ok((row.get(0)?, row.get(1)?)),
                    ) {
                        Ok(val) => val,
                        Err(err) => {
                            eprintln!(
                                "Не удалось получить id и is_favorite по пути {}: {err}",
                                m.file_path.display()
                            );
                            continue;
                        }
                    };
                    let is_favorite = is_fav_int != 0;

                    let mut parsed_ok = false;

                    let epub_parser = ebook_parsers::EpubParser::new();
                    if epub_parser.can_parse(&m.file_path) {
                        match epub_parser.parse(&m.file_path) {
                            Ok(parsed) => {
                                parsed_books.push((book_id, is_favorite, parsed));
                                parsed_ok = true;
                            }
                            Err(err) => {
                                eprintln!(
                                    "[Load Error] Не удалось распарсить EPUB '{}': {}",
                                    m.file_path.display(),
                                    err
                                );
                            }
                        }
                    }

                    if !parsed_ok {
                        let fb2_parser = ebook_parsers::Fb2Parser::new();
                        match fb2_parser.parse(&m.file_path) {
                            Ok(parsed) => {
                                parsed_books.push((book_id, is_favorite, parsed));
                                parsed_ok = true;
                            }
                            Err(err) => {
                                if fb2_parser.can_parse(&m.file_path) {
                                    eprintln!(
                                        "[Load Error] Не удалось распарсить FB2 '{}': {}",
                                        m.file_path.display(),
                                        err
                                    );
                                }
                            }
                        }
                    }

                    if !parsed_ok {
                        let txt_parser = ebook_parsers::TxtParser::new();
                        if let Ok(parsed) = txt_parser.parse(&m.file_path) {
                            parsed_books.push((book_id, is_favorite, parsed));
                        } else {
                            eprintln!(
                                "[Load Error] Полностью не удалось определить формат файла: {}",
                                m.file_path.display()
                            );
                        }
                    }
                }
                parsed_books
            }
            Err(err) => {
                eprintln!("Ошибка загрузки книг из базы: {err}");
                Vec::new()
            }
        }
    };

    let books: Rc<RefCell<Vec<(i64, bool, ebook_parsers::ParsedBook)>>> =
        Rc::new(RefCell::new(load_books_from_db()));

    let active_filter_mode: Rc<RefCell<&'static str>> = Rc::new(RefCell::new("all"));
    let selected_sidebar_idx: Rc<RefCell<i32>> = Rc::new(RefCell::new(1));

    let refresh_library: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));
    let refresh_all_books_cell: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));
    let update_sidebar_cell: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));

    let add_callback_cell: Rc<
        RefCell<Option<Rc<dyn Fn((ebook_parsers::ParsedBook, std::path::PathBuf))>>>,
    > = Rc::new(RefCell::new(None));

    let open_book_handler: Rc<RefCell<Option<Rc<dyn Fn(usize)>>>> = Rc::new(RefCell::new(None));
    let get_open_cb = {
        let handler_ref = open_book_handler.clone();
        move || handler_ref.borrow().as_ref().unwrap().clone()
    };

    let nav_callback: Rc<dyn Fn(&'static str)> = {
        let stack = views_stack.clone();
        let refresh_all = refresh_all_books_cell.clone();
        let refresh_library_for_nav = refresh_library.clone();
        let filter_mode = active_filter_mode.clone();
        let selected_idx = selected_sidebar_idx.clone();
        let update_sb_cell = update_sidebar_cell.clone();

        Rc::new(move |nav_id: &'static str| {
            println!("NAV CLICKED: {nav_id}");
            match nav_id {
                "home" | "recent" => {
                    *selected_idx.borrow_mut() = if nav_id == "recent" { 1 } else { 0 };
                    if let Some(refresh) = refresh_library_for_nav.borrow().as_ref() {
                        refresh();
                    }
                    stack.set_visible_child_name("library");
                }
                "all" | "favorite" | "read" => {
                    let idx = match nav_id {
                        "all" => 0,
                        "favorite" => 2,
                        "read" => 3,
                        _ => 0,
                    };
                    *selected_idx.borrow_mut() = idx;
                    *filter_mode.borrow_mut() = nav_id;
                    if let Some(refresh) = refresh_all.borrow().as_ref() {
                        refresh();
                    }
                    stack.set_visible_child_name("all_books");
                }
                _ => return,
            }

            if let Some(update_sb) = update_sb_cell.borrow().as_ref() {
                update_sb();
            }
        })
    };

    let update_sidebar = {
        let sidebar_box = sidebar_container.clone();
        let window_ref = window.clone();
        let books_ref = books.clone();
        let db_conn_ref = db_conn.clone();
        let add_cb_cell = add_callback_cell.clone();
        let nav_cb = nav_callback.clone();
        let selected_idx_ref = selected_sidebar_idx.clone();

        Rc::new(move || {
            let was_visible = sidebar_box.is_visible();

            while let Some(child) = sidebar_box.first_child() {
                sidebar_box.remove(&child);
            }

            let current_books = books_ref.borrow();
            let current_count = current_books.len();
            let fav_count = current_books.iter().filter(|(_, is_fav, _)| *is_fav).count();
            drop(current_books);

            let (recent_count, read_count) = {
                let conn = db_conn_ref.borrow();
                let recent = conn
                    .query_row("SELECT COUNT(*) FROM reading_progress", [], |row| {
                        row.get::<_, i64>(0)
                    })
                    .unwrap_or(0) as usize;

                let read = conn
                    .query_row(
                        "SELECT COUNT(*) FROM reading_progress WHERE percentage >= 99.9",
                        [],
                        |row| row.get::<_, i64>(0),
                    )
                    .unwrap_or(0) as usize;

                (recent, read)
            };

            let active_nav_idx = *selected_idx_ref.borrow();

            if let Some(add_fn) = add_cb_cell.borrow().as_ref().cloned() {
                sidebar::create_sidebar(
                    &sidebar_box,
                    &window_ref,
                    current_count,
                    recent_count,
                    fav_count,
                    read_count,
                    active_nav_idx,
                    add_fn,
                    nav_cb.clone(),
                );
            }

            sidebar_box.set_visible(was_visible);
        })
    };

    *update_sidebar_cell.borrow_mut() = Some(update_sidebar.clone());

    let toggle_favorite_handler: Rc<RefCell<Option<Rc<dyn Fn(i64)>>>> = Rc::new(RefCell::new(None));
    {
        let db_conn_fav = db_conn.clone();
        let books_fav = books.clone();
        let refresh_lib_fav = refresh_library.clone();
        let refresh_all_fav = refresh_all_books_cell.clone();
        let refresh_search_fav = refresh_search_cell.clone();
        let update_sb_fav = update_sidebar.clone();

        *toggle_favorite_handler.borrow_mut() = Some(Rc::new(move |book_id: i64| {
            let mut new_state_int: i64 = 0;
            let mut found = false;

            if let Some((_, is_fav, _)) = books_fav
                .borrow_mut()
                .iter_mut()
                .find(|(id, _, _)| *id == book_id)
            {
                *is_fav = !*is_fav;
                new_state_int = if *is_fav { 1 } else { 0 };
                found = true;
            }

            if !found {
                return;
            }

            {
                let conn = db_conn_fav.borrow();
                if let Err(err) = conn.execute(
                    "UPDATE books SET is_favorite = ?1 WHERE id = ?2",
                    rusqlite::params![new_state_int, book_id],
                ) {
                    eprintln!("Не удалось обновить is_favorite для книги {book_id}: {err}");
                }
            }

            if let Some(refresh_fn) = refresh_lib_fav.borrow().as_ref() {
                refresh_fn();
            }
            if let Some(refresh_fn) = refresh_all_fav.borrow().as_ref() {
                refresh_fn();
            }
            if let Some(refresh_fn) = refresh_search_fav.borrow().as_ref() {
                refresh_fn();
            }
            update_sb_fav();
        }));
    }

    let get_fav_cb = {
        let handler_ref = toggle_favorite_handler.clone();
        move || handler_ref.borrow().as_ref().unwrap().clone()
    };

    let db_conn_for_del = db_conn.clone();
    let books_for_del = books.clone();
    let window_for_del = window.clone();
    let refresh_library_for_del = refresh_library.clone();

    let on_delete_book: Rc<dyn Fn(i64)> = {
        let window_for_del = window_for_del.clone();
        let db_conn_ref = db_conn_for_del.clone();
        let books_ref = books_for_del.clone();
        let refresh_library_for_del = refresh_library_for_del.clone();
        let refresh_all_books_for_del = refresh_all_books_cell.clone();
        let refresh_search_for_del = refresh_search_cell.clone();
        let update_sb_del = update_sidebar.clone();

        Rc::new(move |book_id: i64| {
            let window_ref = window_for_del.clone();
            let db_conn_ref = db_conn_ref.clone();
            let books_ref = books_ref.clone();
            let refresh_cell = refresh_library_for_del.clone();
            let refresh_all = refresh_all_books_for_del.clone();
            let refresh_search = refresh_search_for_del.clone();
            let update_sb_inner = update_sb_del.clone();

            let dialog = adw::AlertDialog::new(
                Some("Удалить книгу?"),
                Some("Вы действительно хотите удалить эту книгу из библиотеки? Прогресс чтения также будет удален."),
            );
            dialog.add_response("cancel", "Отмена");
            dialog.add_response("delete", "Удалить");
            dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
            dialog.set_default_response(Some("cancel"));
            dialog.set_close_response("cancel");

            dialog.connect_response(None, move |dlg, response| {
                if response == "delete" {
                    let conn = db_conn_ref.borrow();
                    let _ = conn.execute(
                        "DELETE FROM books WHERE id = ?1",
                        rusqlite::params![book_id],
                    );
                    let _ = conn.execute(
                        "DELETE FROM reading_progress WHERE book_id = ?1",
                        rusqlite::params![book_id],
                    );
                    drop(conn);

                    books_ref.borrow_mut().retain(|(id, _, _)| *id != book_id);

                    update_sb_inner();

                    if let Some(refresh_fn) = refresh_cell.borrow().as_ref() {
                        refresh_fn();
                    }
                    if let Some(refresh_fn) = refresh_all.borrow().as_ref() {
                        refresh_fn();
                    }
                    if let Some(refresh_fn) = refresh_search.borrow().as_ref() {
                        refresh_fn();
                    }
                }
                dlg.close();
            });

            dialog.present(Some(&window_ref));
        })
    };

    let refresh_library_fn = {
        let stack_ref = views_stack.clone();
        let books_ref = books.clone();
        let db_conn_for_views = db_conn.clone();
        let del_cb = on_delete_book.clone();
        let fav_cb_getter = get_fav_cb.clone();

        Rc::new(move |on_open_book_cb: Rc<dyn Fn(usize)>| {
            let b_list = books_ref.borrow();

            let mut active_idx: Option<usize> = None;
            let mut active_progress = None;

            {
                let conn = db_conn_for_views.borrow();
                let mut stmt = match conn
                    .prepare("SELECT book_id FROM reading_progress ORDER BY last_read_at DESC")
                {
                    Ok(s) => s,
                    Err(_) => return,
                };

                let ids_iter = stmt.query_map([], |row| row.get::<_, i64>(0)).unwrap();

                for id_res in ids_iter {
                    let Ok(b_id) = id_res else { continue };
                    if let Some(pos) = b_list.iter().position(|(id, _, _)| *id == b_id) {
                        active_idx = Some(pos);

                        if let Ok(Some((last_pos, percentage, _))) =
                            ebook_db::ProgressRepository::get_progress(&conn, b_id)
                        {
                            let parts: Vec<&str> = last_pos.split(':').collect();
                            let chapter_idx = if parts.len() == 2 {
                                parts[0].parse::<usize>().unwrap_or(0)
                            } else {
                                0
                            };
                            active_progress = Some((percentage, chapter_idx as i32));
                        }
                        break;
                    }
                }
            }

            let active_idx = active_idx.unwrap_or(0);
            let del_cb_inner = del_cb.clone();
            let fav_cb_inner = fav_cb_getter();

            let library_view = create_library_view(
                &b_list,
                active_progress,
                active_idx,
                move |idx| {
                    on_open_book_cb(idx);
                },
                move |id| {
                    (*del_cb_inner)(id);
                },
                move |id| {
                    (*fav_cb_inner)(id);
                },
            );

            if let Some(old_library) = stack_ref.child_by_name("library") {
                stack_ref.remove(&old_library);
            }

            stack_ref.add_named(&library_view, Some("library"));
        })
    };

    *refresh_library.borrow_mut() = {
        let ref_for_cell = refresh_library_fn.clone();
        let get_cb_for_cell = get_open_cb.clone();
        Some(Rc::new(move || {
            ref_for_cell(get_cb_for_cell());
        }))
    };

    let appearance_for_open = appearance_state.clone();
    let active_jump_for_open = active_reader_jump.clone();
    {
        let stack_for_reader = views_stack.clone();
        let sidebar_for_reader = sidebar_container.clone();
        let books_for_reader = books.clone();
        let ref_cell_for_reader = refresh_library.clone();
        let db_conn_for_open = db_conn.clone();
        let update_sb_reader = update_sidebar.clone();
        let refresh_reader_for_open = refresh_reader_cell.clone();
        let active_jump_cell = active_jump_for_open.clone();

        *open_book_handler.borrow_mut() = Some(Rc::new(move |book_index: usize| {
            let b_list = books_for_reader.borrow();
            if let Some((book_id, _, book)) = b_list.get(book_index) {
                let sidebar_b = sidebar_for_reader.clone();
                let ref_cell_inner = ref_cell_for_reader.clone();
                let db_conn_reader = db_conn_for_open.clone();
                let update_sb_inner = update_sb_reader.clone();

                let cell_for_set = refresh_reader_for_open.clone();
                let cell_for_back = refresh_reader_for_open.clone();
                let jump_cell_set = active_jump_cell.clone();
                let jump_cell_back = active_jump_cell.clone();

                let (reader, refresh_cb, jump_cb) = reader_zone::create_reader_view(
                    book,
                    *book_id,
                    db_conn_reader,
                    appearance_for_open.clone(),
                    move || {
                        sidebar_b.set_visible(true);
                        update_sb_inner();
                        if let Some(refresh_rc) = ref_cell_inner.borrow().as_ref() {
                            refresh_rc();
                        }
                        *cell_for_back.borrow_mut() = None;
                        *jump_cell_back.borrow_mut() = None;
                    },
                );

                *cell_for_set.borrow_mut() = Some(refresh_cb);
                *jump_cell_set.borrow_mut() = Some((*book_id, jump_cb));

                if let Some(old_reader) = stack_for_reader.child_by_name("reader") {
                    stack_for_reader.remove(&old_reader);
                }

                stack_for_reader.add_named(&reader, Some("reader"));
                sidebar_for_reader.set_visible(false);
                stack_for_reader.set_visible_child_name("reader");
            }
        }));
    }

    let bookmarks_popover = crate::notes::create_header_bookmarks_popover(
        &bookmarks_btn,
        db_conn.clone(),
        books.clone(),
        {
            let get_cb = get_open_cb.clone();
            let books_ref = books.clone();
            let jump_cell = active_reader_jump.clone();
            let stack_ref = views_stack.clone();

            move |book_idx, chapter_idx, page_idx, highlight_text| {
                let target_book_id = books_ref.borrow().get(book_idx).map(|(id, _, _)| *id);
                let already_opened = jump_cell
                    .borrow()
                    .as_ref()
                    .map(|(opened_id, _)| Some(*opened_id) == target_book_id)
                    .unwrap_or(false);

                if !already_opened {
                    (get_cb())(book_idx);
                } else {
                    stack_ref.set_visible_child_name("reader");
                }

                if let Some((_, jump_fn)) = jump_cell.borrow().as_ref() {
                    jump_fn(chapter_idx, page_idx, highlight_text);
                }
            }
        },
    );
    let _ = bookmarks_popover;

    refresh_library_fn(get_open_cb());

    {
        let stack_ref = views_stack.clone();
        let books_ref = books.clone();
        let db_conn_for_refresh = db_conn.clone();
        let del_cb = on_delete_book.clone();
        let get_cb = get_open_cb.clone();
        let fav_cb_getter = get_fav_cb.clone();
        let filter_mode = active_filter_mode.clone();

        let refresh_fn: Rc<dyn Fn()> = Rc::new(move || {
            let b_list = books_ref.borrow();
            let mode = *filter_mode.borrow();

            let (orig_indices, filtered_books): (
                Vec<usize>,
                Vec<(i64, bool, ebook_parsers::ParsedBook)>,
            ) = match mode {
                "favorite" => {
                    let filtered_with_indices: Vec<(usize, (i64, bool, ebook_parsers::ParsedBook))> =
                        b_list
                            .iter()
                            .enumerate()
                            .filter(|(_, (_, is_fav, _))| *is_fav)
                            .map(|(orig_idx, item)| (orig_idx, item.clone()))
                            .collect();

                    let indices: Vec<usize> = filtered_with_indices.iter().map(|(idx, _)| *idx).collect();
                    let books: Vec<_> = filtered_with_indices
                        .into_iter()
                        .map(|(_, item)| item)
                        .collect();
                    (indices, books)
                }
                "read" => {
                    let read_book_ids: Vec<i64> = {
                        let conn = db_conn_for_refresh.borrow();
                        let prep = conn
                            .prepare("SELECT book_id FROM reading_progress WHERE percentage >= 99.9");
                        match prep {
                            Ok(mut stmt) => match stmt.query_map([], |row| row.get::<_, i64>(0)) {
                                Ok(rows) => rows.filter_map(Result::ok).collect(),
                                Err(_) => Vec::new(),
                            },
                            Err(_) => Vec::new(),
                        }
                    };

                    let filtered_with_indices: Vec<(usize, (i64, bool, ebook_parsers::ParsedBook))> =
                        b_list
                            .iter()
                            .enumerate()
                            .filter(|(_, (book_id, _, _))| read_book_ids.contains(book_id))
                            .map(|(orig_idx, item)| (orig_idx, item.clone()))
                            .collect();

                    let indices: Vec<usize> = filtered_with_indices.iter().map(|(idx, _)| *idx).collect();
                    let books: Vec<_> = filtered_with_indices
                        .into_iter()
                        .map(|(_, item)| item)
                        .collect();
                    (indices, books)
                }
                _ => ((0..b_list.len()).collect(), b_list.clone()),
            };

            let on_open = get_cb();
            let del = del_cb.clone();
            let fav = fav_cb_getter();

            let view = all_books_view::create_all_books_view(
                &filtered_books,
                mode,
                move |filtered_idx| {
                    if let Some(&orig_idx) = orig_indices.get(filtered_idx) {
                        on_open(orig_idx);
                    }
                },
                move |id| (*del)(id),
                move |id| (*fav)(id),
            );

            if let Some(old) = stack_ref.child_by_name("all_books") {
                stack_ref.remove(&old);
            }
            stack_ref.add_named(&view, Some("all_books"));
        });

        *refresh_all_books_cell.borrow_mut() = Some(refresh_fn);
    }

    {
        let stack_ref = views_stack.clone();
        let books_ref = books.clone();
        let query_ref = search_query.clone();
        let del_cb = on_delete_book.clone();
        let get_cb = get_open_cb.clone();
        let fav_cb_getter = get_fav_cb.clone();

        let refresh_search_fn: Rc<dyn Fn()> = Rc::new(move || {
            let current_query = query_ref.borrow().clone();
            let q_lower = current_query.to_lowercase();
            let b_list = books_ref.borrow();

            let filtered_with_indices: Vec<(usize, (i64, bool, ebook_parsers::ParsedBook))> =
                b_list
                    .iter()
                    .enumerate()
                    .filter(|(_, (_, _, book))| book.title.to_lowercase().contains(&q_lower))
                    .map(|(orig_idx, item)| (orig_idx, item.clone()))
                    .collect();

            let orig_indices: Vec<usize> =
                filtered_with_indices.iter().map(|(idx, _)| *idx).collect();
            let filtered_books: Vec<_> = filtered_with_indices
                .into_iter()
                .map(|(_, item)| item)
                .collect();

            let on_open = get_cb();
            let del = del_cb.clone();
            let fav = fav_cb_getter();

            let view = search::create_search_view(
                &filtered_books,
                &current_query,
                move |filtered_idx| {
                    if let Some(&orig_idx) = orig_indices.get(filtered_idx) {
                        on_open(orig_idx);
                    }
                },
                move |id| (*del)(id),
                move |id| (*fav)(id),
            );

            if let Some(old) = stack_ref.child_by_name("search_results") {
                stack_ref.remove(&old);
            }
            stack_ref.add_named(&view, Some("search_results"));
        });

        *refresh_search_cell.borrow_mut() = Some(refresh_search_fn);
    }

    let on_book_added: Rc<dyn Fn((ebook_parsers::ParsedBook, std::path::PathBuf))> = {
        let books_for_add = books.clone();
        let conn_for_add = db_conn.clone();
        let ref_cell_for_add = refresh_library.clone();
        let refresh_all_for_add = refresh_all_books_cell.clone();
        let refresh_search_for_add = refresh_search_cell.clone();
        let update_sb_add = update_sidebar.clone();

        let cb = add_callback_cell.clone();

        let inner_cb = {
            Rc::new(
                move |(book, file_path): (ebook_parsers::ParsedBook, std::path::PathBuf)| {
                    println!(
                        "Добавлена книга: {} (глав: {})",
                        book.title,
                        book.chapters.len()
                    );

                    let book_uuid = uuid::Uuid::new_v4().to_string();
                    let new_book_model = ebook_core::Book::new(
                        book_uuid,
                        book.title.clone(),
                        book.author.clone(),
                        book.format,
                        file_path,
                        chrono::Utc::now().timestamp(),
                    );

                    let conn = conn_for_add.borrow();
                    let mut inserted_id = 0_i64;
                    if let Err(err) = ebook_db::BookRepository::insert_book(&conn, &new_book_model)
                    {
                        eprintln!("Не удалось сохранить книгу в базу данных: {err}");
                    } else {
                        inserted_id = conn.last_insert_rowid();
                    }
                    drop(conn);

                    books_for_add.borrow_mut().push((inserted_id, false, book));

                    update_sb_add();

                    if let Some(refresh_rc) = ref_cell_for_add.borrow().as_ref() {
                        refresh_rc();
                    }
                    if let Some(refresh_rc) = refresh_all_for_add.borrow().as_ref() {
                        refresh_rc();
                    }
                    if let Some(refresh_rc) = refresh_search_for_add.borrow().as_ref() {
                        refresh_rc();
                    }
                },
            )
        };

        *cb.borrow_mut() = Some(inner_cb.clone());
        inner_cb
    };

    let _ = on_book_added;
    update_sidebar();

    let conn_for_auth = db_conn.clone();
    let conn_for_reg = db_conn.clone();
    
    let stack_for_auth_1 = views_stack.clone();
    let stack_for_auth_2 = views_stack.clone();
    let stack_for_auth_3 = views_stack.clone();

    let stack_for_reg_1 = views_stack.clone();
    let stack_for_reg_2 = views_stack.clone();
    let stack_for_reg_3 = views_stack.clone();
    
    let sidebar_for_auth = sidebar_container.clone();
    let sidebar_for_reg = sidebar_container.clone();
    
    let refresh_lib_for_auth = refresh_library.clone();
    let refresh_lib_for_reg_guest = refresh_library.clone();
    let refresh_lib_for_auth_guest = refresh_library.clone();

    let account_label_for_login = account_label.clone();
    let account_label_for_guest_auth = account_label.clone();
    let account_label_for_guest_reg = account_label.clone();

    let window_for_auth_err = window.clone();
    let window_for_reg_err = window.clone();

    let auth = create_auth_view(
        move |email, password| {
            let stack = stack_for_auth_1.clone();
            let sb = sidebar_for_auth.clone();
            let ref_lib = refresh_lib_for_auth.clone();
            let lbl = account_label_for_login.clone();
            let win = window_for_auth_err.clone();
            let email_to_save = email.clone();

            crate::regauth::auth_controller::handle_login(
                conn_for_auth.clone(),
                email,
                password,
                move |username| {
                    setting::settings_storage::save_session(&email_to_save);

                    lbl.set_text(&username);
                    sb.set_visible(true);
                    if let Some(refresh_rc) = ref_lib.borrow().as_ref() {
                        refresh_rc();
                    }
                    stack.set_visible_child_name("library");
                },
                move |err| {
                    let dialog = adw::AlertDialog::new(
                        Some("Ошибка входа"),
                        Some(err),
                    );
                    dialog.add_response("ok", "OK");
                    dialog.set_default_response(Some("ok"));
                    dialog.present(Some(&win));
                },
            );
        },
        {
            let stack = stack_for_auth_2.clone();
            move || {
                stack.set_visible_child_name("register");
            }
        },
        {
            let stack = stack_for_auth_3.clone();
            let sb = sidebar_container.clone();
            let ref_lib = refresh_lib_for_auth_guest.clone();
            let lbl = account_label_for_guest_auth.clone();
            move || {
                setting::settings_storage::save_session("guest");

                lbl.set_text("Гость");
                sb.set_visible(true);
                if let Some(refresh_rc) = ref_lib.borrow().as_ref() {
                    refresh_rc();
                }
                stack.set_visible_child_name("library");
            }
        },
    );
    views_stack.add_named(&auth, Some("auth"));

    let register = create_register_view(
        {
            let stack_for_reg_1 = stack_for_reg_1.clone();
            let win_for_reg_err = window_for_reg_err.clone();
            let conn_for_reg = conn_for_reg.clone();
            let sidebar_for_reg = sidebar_for_reg.clone();
            let refresh_library = refresh_library.clone();
            let account_label = account_label.clone();

            move |name, email, password| {
                let stack = stack_for_reg_1.clone();
                let win = win_for_reg_err.clone();
                let email_to_save = email.clone();
                let sb = sidebar_for_reg.clone();
                let ref_lib = refresh_library.clone();
                let lbl = account_label.clone();

                crate::regauth::auth_controller::handle_register(
                    conn_for_reg.clone(),
                    name,
                    email,
                    password,
                    move || {
                        setting::settings_storage::save_session(&email_to_save);
                        let display_name = email_to_save
                            .split('@')
                            .next()
                            .unwrap_or(&email_to_save);
                        lbl.set_text(display_name);
                        sb.set_visible(true);
                        if let Some(refresh_rc) = ref_lib.borrow().as_ref() {
                            refresh_rc();
                        }
                        stack.set_visible_child_name("library");
                    },
                    move |err| {
                        let dialog = adw::AlertDialog::new(
                            Some("Ошибка регистрации"),
                            Some(err),
                        );
                        dialog.add_response("ok", "OK");
                        dialog.set_default_response(Some("ok"));
                        dialog.present(Some(&win));
                    },
                );
            }
        },
        {
            let stack = stack_for_reg_2.clone();
            move || {
                stack.set_visible_child_name("auth");
            }
        },
        {
            let stack = stack_for_reg_3.clone();
            let sb = sidebar_for_reg.clone();
            let ref_lib = refresh_lib_for_reg_guest.clone();
            let lbl = account_label_for_guest_reg.clone();
            move || {
                setting::settings_storage::save_session("guest");

                lbl.set_text("Гость");
                sb.set_visible(true);
                if let Some(refresh_rc) = ref_lib.borrow().as_ref() {
                    refresh_rc();
                }
                stack.set_visible_child_name("library");
            }
        },
    );
    views_stack.add_named(&register, Some("register"));

    if is_logged_in {
        sidebar_container.set_visible(true);
        views_stack.set_visible_child_name("library");
    } else {
        sidebar_container.set_visible(false);
        views_stack.set_visible_child_name("auth");
    }

    main_area.append(&views_stack);
    root_box.append(&main_area);
    window.set_content(Some(&root_box));
    window.present();
}

fn create_header_bar(
    window: &ApplicationWindow,
    dynamic_provider: &CssProvider,
    appearance_state: Rc<RefCell<setting::AppearanceSettings>>,
    sidebar: &Widget,
    views_stack: &Stack,
    sidebar_container: &gtk4::Box,
    refresh_reader_cell: Rc<RefCell<Option<Rc<dyn Fn()>>>>,
    search_query: Rc<RefCell<String>>,
    refresh_search_cell: Rc<RefCell<Option<Rc<dyn Fn()>>>>,
    initial_display_name: &str,
) -> (HeaderBar, Label, Button) {
    let header_bar = HeaderBar::new();

    let toggle_sidebar_btn = Button::builder()
        .icon_name("sidebar-show-symbolic")
        .tooltip_text("Боковая панель")
        .build();

    let sidebar_ref = sidebar.clone();
    toggle_sidebar_btn.connect_clicked(move |_| {
        let next_visible = !sidebar_ref.is_visible();
        println!("TOGGLE SIDEBAR CLICKED -> visible: {next_visible}");
        sidebar_ref.set_visible(next_visible);
    });
    header_bar.pack_start(&toggle_sidebar_btn);

    let account_box = gtk4::Box::new(Orientation::Horizontal, 6);
    let account_icon = Image::from_icon_name("avatar-default-symbolic");
    let account_label = Label::new(Some(initial_display_name));
    account_label.add_css_class("caption");

    account_box.append(&account_icon);
    account_box.append(&account_label);

    let account_btn = Button::builder()
        .tooltip_text("Аккаунт")
        .css_classes(vec!["flat".to_string()])
        .child(&account_box)
        .build();

    let stack_ref = views_stack.clone();
    let sidebar_box_ref = sidebar_container.clone();
    account_btn.connect_clicked(move |_| {
        sidebar_box_ref.set_visible(false);
        stack_ref.set_visible_child_name("auth");
    });
    header_bar.set_title_widget(Some(&account_btn));

    let search_btn = Button::builder()
        .icon_name("system-search-symbolic")
        .tooltip_text("Поиск")
        .build();

    let search_entry = SearchEntry::builder()
        .placeholder_text("Поиск по названию...")
        .width_chars(25)
        .build();

    let search_popover = Popover::builder()
        .child(&search_entry)
        .autohide(true)
        .build();
    search_popover.set_parent(&search_btn);

    let popover_for_btn = search_popover.clone();
    let entry_for_btn = search_entry.clone();
    search_btn.connect_clicked(move |_| {
        if popover_for_btn.is_visible() {
            popover_for_btn.popdown();
        } else {
            popover_for_btn.popup();
            entry_for_btn.grab_focus();
        }
    });

    let q_ref = search_query.clone();
    let stack_for_search = views_stack.clone();
    let refresh_search_fn = refresh_search_cell.clone();
    let sidebar_for_search = sidebar_container.clone();

    search_entry.connect_search_changed(move |entry| {
        let text = entry.text();
        *q_ref.borrow_mut() = text.to_string();

        if text.is_empty() {
            stack_for_search.set_visible_child_name("library");
        } else {
            sidebar_for_search.set_visible(true);
            if let Some(refresh_fn) = refresh_search_fn.borrow().as_ref() {
                refresh_fn();
            }
            stack_for_search.set_visible_child_name("search_results");
        }
    });

    let q_ref_clear = search_query.clone();
    let stack_for_clear = views_stack.clone();
    let popover_for_stop = search_popover.clone();
    search_entry.connect_stop_search(move |entry| {
        if entry.text().is_empty() {
            popover_for_stop.popdown();
        } else {
            entry.set_text("");
            *q_ref_clear.borrow_mut() = String::new();
            stack_for_clear.set_visible_child_name("library");
        }
    });

    let bookmarks_btn = Button::builder()
        .icon_name("user-bookmarks-symbolic")
        .tooltip_text("Закладки")
        .build();
    let settings_btn = Button::builder()
        .icon_name("emblem-system-symbolic")
        .tooltip_text("Настройки")
        .build();

    let settings_btn_widget: Widget = settings_btn.clone().upcast();
    let initial_appearance = appearance_state.borrow().clone();
    let win_for_settings = window.clone();
    let provider_for_settings = dynamic_provider.clone();
    let state_for_settings = appearance_state;
    let refresh_reader_for_settings = refresh_reader_cell.clone();

    let appearance_window = setting::create_appearance_popover(
        &settings_btn_widget,
        initial_appearance,
        move |updated| {
            *state_for_settings.borrow_mut() = updated.clone();
            setting::save_appearance_settings(&updated);
            apply_global_appearance(&win_for_settings, &provider_for_settings, &updated);

            if let Some(cb) = refresh_reader_for_settings.borrow().as_ref() {
                cb();
            }
        },
    );

    appearance_window.set_transient_for(Some(window));

    let window_for_toggle = appearance_window.clone();
    settings_btn.connect_clicked(move |_| {
        if window_for_toggle.is_visible() {
            window_for_toggle.set_visible(false);
        } else {
            window_for_toggle.set_visible(true);
            window_for_toggle.present();
        }
    });

    header_bar.pack_end(&settings_btn);
    header_bar.pack_end(&bookmarks_btn);
    header_bar.pack_end(&search_btn);

    (header_bar, account_label, bookmarks_btn)
}

