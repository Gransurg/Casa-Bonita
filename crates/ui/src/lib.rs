mod all_books_view;
mod filters;
mod handlers;
mod header;
mod navigation;
pub mod notes;
mod pagination;
pub mod reader_zone;
mod regauth;
pub mod search;
pub mod setting;
mod sidebar;
mod state;
mod views;
mod window;

use adw::prelude::*;
use adw::{Application, ApplicationWindow};
use filters::{BooksViewMode, SortMode};
use gtk4::{Orientation, Stack, Widget};
use regauth::{create_auth_view, create_register_view};
use sidebar::SidebarRecentBook;
use std::cell::RefCell;
use std::rc::Rc;

pub fn run_app() -> adw::glib::ExitCode {
    let app = Application::builder()
        .application_id("com.github.Gransurg.Casa-Bonita")
        .build();

    app.connect_startup(|_| window::load_css());
    app.connect_activate(|app| {
        build_ui(app);
    });
    app.run()
}

pub fn apply_global_appearance(
    window: &ApplicationWindow,
    dynamic_provider: &gtk4::CssProvider,
    settings: &setting::AppearanceSettings,
) {
    window::apply_global_appearance(window, dynamic_provider, settings);
}

fn build_ui(app: &Application) {
    let db_path = std::path::Path::new("list.db");
    let db_conn = match ebook_db::init_database(db_path) {
        Ok(conn) => conn,
        Err(err) => {
            eprintln!("Ошибка инициализации базы данных: {err}");
            std::process::exit(1);
        }
    };

    let app_state = state::AppState::new(db_conn);
    let toggle_reader_sidebar: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));

    let (window, dynamic_css_provider, root_box, main_area) =
        window::create_main_window(app, &app_state.appearance_state.borrow());

    let saved_email = setting::settings_storage::load_session();
    let is_logged_in = saved_email.is_some();
    let initial_display_name = saved_email
        .as_ref()
        .map(|email| email.split('@').next().unwrap_or(email).to_string())
        .unwrap_or_else(|| "Гость".to_string());

    let sidebar_container = gtk4::Box::new(Orientation::Vertical, 0);
    sidebar_container.set_visible(is_logged_in);
    root_box.append(&sidebar_container);

    let views_stack = Stack::new();
    views_stack.set_vexpand(true);

    let (header_bar, account_label, bookmarks_btn) = header::create_header_bar(
        &window,
        &dynamic_css_provider,
        app_state.appearance_state.clone(),
        sidebar_container.upcast_ref::<Widget>(),
        &views_stack,
        &sidebar_container,
        app_state.refresh_reader.clone(),
        toggle_reader_sidebar.clone(),
        app_state.search_query.clone(),
        app_state.refresh_search.clone(),
        &initial_display_name,
    );
    main_area.append(&header_bar);

    let add_callback_cell: Rc<
        RefCell<Option<Rc<dyn Fn((ebook_parsers::ParsedBook, std::path::PathBuf))>>>,
    > = Rc::new(RefCell::new(None));
    let open_book_handler: Rc<RefCell<Option<Rc<dyn Fn(usize)>>>> = Rc::new(RefCell::new(None));

    let get_open_cb = {
        let handler_ref = open_book_handler.clone();
        move || handler_ref.borrow().as_ref().unwrap().clone()
    };

    let toggle_favorite_handler: Rc<RefCell<Option<Rc<dyn Fn(i64)>>>> = Rc::new(RefCell::new(None));
    {
        let db_conn_fav = app_state.db_conn.clone();
        let books_fav = app_state.books.clone();
        let ref_lib_fav = app_state.refresh_library.clone();
        let ref_all_fav = app_state.refresh_all_books.clone();
        let ref_search_fav = app_state.refresh_search.clone();
        let update_sb_fav = app_state.update_sidebar.clone();

        *toggle_favorite_handler.borrow_mut() = Some(Rc::new(move |book_id: i64| {
            let new_state_int;
            if let Some((_, is_fav, _)) = books_fav
                .borrow_mut()
                .iter_mut()
                .find(|(id, _, _)| *id == book_id)
            {
                *is_fav = !*is_fav;
                new_state_int = if *is_fav { 1 } else { 0 };
            } else {
                return;
            }

            let conn = db_conn_fav.borrow();
            let _ = conn.execute(
                "UPDATE books SET is_favorite = ?1 WHERE id = ?2",
                rusqlite::params![new_state_int, book_id],
            );
            drop(conn);

            handlers::refresh_all_views(&ref_lib_fav, &ref_all_fav, &ref_search_fav, &|| {
                if let Some(f) = update_sb_fav.borrow().as_ref() {
                    f();
                }
            });
        }));
    }

    let get_fav_cb = {
        let handler_ref = toggle_favorite_handler.clone();
        move || handler_ref.borrow().as_ref().unwrap().clone()
    };

    let on_delete_book: Rc<dyn Fn(i64)> = {
        let window_for_del = window.clone();
        let db_conn_ref = app_state.db_conn.clone();
        let books_ref = app_state.books.clone();
        let refresh_library_for_del = app_state.refresh_library.clone();
        let refresh_all_books_for_del = app_state.refresh_all_books.clone();
        let refresh_search_for_del = app_state.refresh_search.clone();
        let update_sb_del = app_state.update_sidebar.clone();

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
                Some(
                    "Вы действительно хотите удалить эту книгу из библиотеки? Прогресс чтения также будет удален.",
                ),
            );
            dialog.add_response("cancel", "Отмена");
            dialog.add_response("delete", "Удалить");
            dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
            dialog.set_default_response(Some("cancel"));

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
                    if let Some(f) = update_sb_inner.borrow().as_ref() {
                        f();
                    }

                    handlers::refresh_all_views(&refresh_cell, &refresh_all, &refresh_search, &|| {});
                }
                dlg.close();
            });
            dialog.present(Some(&window_ref));
        })
    };

    let on_sort_change: Rc<dyn Fn(SortMode)> = {
        let sort_mode_ref = app_state.sort_mode.clone();
        let ref_lib = app_state.refresh_library.clone();
        let ref_all = app_state.refresh_all_books.clone();

        Rc::new(move |new_mode: SortMode| {
            if *sort_mode_ref.borrow() == new_mode {
                return;
            }
            *sort_mode_ref.borrow_mut() = new_mode;
            if let Some(f) = ref_lib.borrow().as_ref() {
                f();
            }
            if let Some(f) = ref_all.borrow().as_ref() {
                f();
            }
        })
    };

    let on_view_mode_change: Rc<dyn Fn(BooksViewMode)> = {
        let books_view_mode_ref = app_state.books_view_mode.clone();
        let ref_all = app_state.refresh_all_books.clone();

        Rc::new(move |new_mode: BooksViewMode| {
            if *books_view_mode_ref.borrow() == new_mode {
                return;
            }
            *books_view_mode_ref.borrow_mut() = new_mode;
            if let Some(f) = ref_all.borrow().as_ref() {
                f();
            }
        })
    };

    let nav_callback = navigation::setup_navigation(
        &views_stack,
        &app_state,
        add_callback_cell.clone(),
        on_delete_book.clone(),
        get_fav_cb.clone(),
        get_open_cb.clone(),
    );

    let update_sidebar = {
        let sidebar_box = sidebar_container.clone();
        let window_ref = window.clone();
        let books_ref = app_state.books.clone();
        let db_conn_ref = app_state.db_conn.clone();
        let add_cb_cell = add_callback_cell.clone();
        let nav_cb = nav_callback.clone();
        let selected_idx_ref = app_state.selected_sidebar_idx.clone();
        let open_cb_getter = get_open_cb.clone();

        Rc::new(move || {
            let was_visible = sidebar_box.is_visible();
            while let Some(child) = sidebar_box.first_child() {
                sidebar_box.remove(&child);
            }

            let current_books = books_ref.borrow();
            let current_count = current_books.len();
            let fav_count = current_books.iter().filter(|(_, is_fav, _)| *is_fav).count();

            let (recent_count, read_count, recent_ids) = {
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
                let ids: Vec<i64> = conn
                    .prepare("SELECT book_id FROM reading_progress ORDER BY last_read_at DESC LIMIT 3")
                    .and_then(|mut stmt| {
                        let rows = stmt.query_map([], |row| row.get::<_, i64>(0))?;
                        Ok(rows.filter_map(Result::ok).collect())
                    })
                    .unwrap_or_default();
                (recent, read, ids)
            };

            let recent_sidebar_books: Vec<SidebarRecentBook> = recent_ids
                .into_iter()
                .filter_map(|b_id| {
                    current_books
                        .iter()
                        .enumerate()
                        .find(|(_, (id, _, _))| *id == b_id)
                        .map(|(idx, (_, _, book))| SidebarRecentBook {
                            book_idx: idx,
                            title: book.title.clone(),
                            author: book.author.clone(),
                            cover_bytes: book.cover.clone(),
                        })
                })
                .collect();

            drop(current_books);

            if let Some(add_fn) = add_cb_cell.borrow().as_ref().cloned() {
                sidebar::create_sidebar(
                    &sidebar_box,
                    &window_ref,
                    current_count,
                    recent_count,
                    fav_count,
                    read_count,
                    *selected_idx_ref.borrow(),
                    &recent_sidebar_books,
                    open_cb_getter(),
                    add_fn,
                    nav_cb.clone(),
                );
            }
            sidebar_box.set_visible(was_visible);
        })
    };
    *app_state.update_sidebar.borrow_mut() = Some(update_sidebar.clone());

    let refresh_library_fn = navigation::init_library_refresh(
        &views_stack,
        &app_state,
        on_delete_book.clone(),
        get_fav_cb.clone(),
        get_open_cb.clone(),
        on_sort_change.clone(),
    );

    *app_state.refresh_library.borrow_mut() = {
        let ref_for_cell = refresh_library_fn.clone();
        let get_cb_for_cell = get_open_cb.clone();
        Some(Rc::new(move || {
            ref_for_cell(get_cb_for_cell());
        }))
    };

    {
        let stack_for_reader = views_stack.clone();
        let sidebar_for_reader = sidebar_container.clone();
        let books_for_reader = app_state.books.clone();
        let ref_cell_for_reader = app_state.refresh_library.clone();
        let db_conn_for_open = app_state.db_conn.clone();
        let update_sb_reader = app_state.update_sidebar.clone();
        let refresh_reader_for_open = app_state.refresh_reader.clone();
        let active_jump_cell = app_state.active_reader_jump.clone();
        let app_state_for_open = app_state.appearance_state.clone();
        let toggle_reader_cell = toggle_reader_sidebar.clone();

        *open_book_handler.borrow_mut() = Some(Rc::new(move |book_index: usize| {
            let b_list = books_for_reader.borrow();
            let book_id = b_list.get(book_index).map(|(id, _, _)| *id);
            let book_opt = b_list.get(book_index).map(|(_, _, book)| book.clone());
            drop(b_list);

            if let (Some(b_id), Some(book)) = (book_id, book_opt) {
                let sidebar_b = sidebar_for_reader.clone();
                let ref_cell_inner = ref_cell_for_reader.clone();
                let update_sb_inner = update_sb_reader.clone();
                let cell_for_back = refresh_reader_for_open.clone();
                let jump_cell_back = active_jump_cell.clone();
                let toggle_cell_back = toggle_reader_cell.clone();

                let (reader, refresh_cb, jump_cb, toggle_sidebar_cb) = reader_zone::create_reader_view(
                    &book,
                    b_id,
                    db_conn_for_open.clone(),
                    app_state_for_open.clone(),
                    move || {
                        sidebar_b.set_visible(true);
                        if let Some(f) = update_sb_inner.borrow().as_ref() {
                            f();
                        }
                        if let Some(refresh_rc) = ref_cell_inner.borrow().as_ref() {
                            refresh_rc();
                        }
                        *cell_for_back.borrow_mut() = None;
                        *jump_cell_back.borrow_mut() = None;
                        *toggle_cell_back.borrow_mut() = None;
                    },
                );

                *refresh_reader_for_open.borrow_mut() = Some(refresh_cb);
                *active_jump_cell.borrow_mut() = Some((b_id, jump_cb));
                *toggle_reader_cell.borrow_mut() = Some(toggle_sidebar_cb);

                if let Some(old) = stack_for_reader.child_by_name("reader") {
                    stack_for_reader.remove(&old);
                }
                stack_for_reader.add_named(&reader, Some("reader"));
                sidebar_for_reader.set_visible(false);
                stack_for_reader.set_visible_child_name("reader");
            }
        }));
    }

    let _ = crate::notes::create_header_bookmarks_popover(
        &bookmarks_btn,
        app_state.db_conn.clone(),
        app_state.books.clone(),
        {
            let get_cb = get_open_cb.clone();
            let books_ref = app_state.books.clone();
            let jump_cell = app_state.active_reader_jump.clone();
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

    refresh_library_fn(get_open_cb());

    {
        let stack_ref = views_stack.clone();
        let books_ref = app_state.books.clone();
        let db_conn_ref = app_state.db_conn.clone();
        let del_cb = on_delete_book.clone();
        let get_cb = get_open_cb.clone();
        let fav_cb_getter = get_fav_cb.clone();
        let filter_mode = app_state.active_filter_mode.clone();
        let sort_mode_ref = app_state.sort_mode.clone();
        let books_view_mode_ref = app_state.books_view_mode.clone();
        let sort_cb = on_sort_change.clone();
        let view_mode_cb = on_view_mode_change.clone();

        *app_state.refresh_all_books.borrow_mut() = Some(Rc::new(move || {
            let b_list = books_ref.borrow();
            let mode = *filter_mode.borrow();
            let current_sort = *sort_mode_ref.borrow();
            let current_view_mode = *books_view_mode_ref.borrow();

            let (orig_indices, filtered_books): (
                Vec<usize>,
                Vec<(i64, bool, ebook_parsers::ParsedBook)>,
            ) = match mode {
                "favorite" => {
                    let filtered: Vec<_> = b_list
                        .iter()
                        .enumerate()
                        .filter(|(_, (_, is_fav, _))| *is_fav)
                        .map(|(i, item)| (i, item.clone()))
                        .collect();
                    (
                        filtered.iter().map(|(i, _)| *i).collect(),
                        filtered.into_iter().map(|(_, item)| item).collect(),
                    )
                }
                "recent" => {
                    let recent_ids: Vec<i64> = {
                        let conn = db_conn_ref.borrow();
                        conn.prepare("SELECT book_id FROM reading_progress ORDER BY last_read_at DESC")
                            .and_then(|mut stmt| {
                                stmt.query_map([], |row| row.get(0))
                                    .map(|rows| rows.filter_map(Result::ok).collect())
                            })
                            .unwrap_or_default()
                    };
                    let mut filtered: Vec<(usize, &(i64, bool, ebook_parsers::ParsedBook))> =
                        Vec::new();
                    for b_id in &recent_ids {
                        if let Some((i, item)) =
                            b_list.iter().enumerate().find(|(_, (id, _, _))| id == b_id)
                        {
                            filtered.push((i, item));
                        }
                    }
                    (
                        filtered.iter().map(|(i, _)| *i).collect(),
                        filtered.into_iter().map(|(_, item)| item.clone()).collect(),
                    )
                }
                "read" => {
                    let read_ids: Vec<i64> = {
                        let conn = db_conn_ref.borrow();
                        conn.prepare(
                            "SELECT book_id FROM reading_progress WHERE percentage >= 99.9",
                        )
                        .and_then(|mut stmt| {
                            stmt.query_map([], |row| row.get(0))
                                .map(|rows| rows.filter_map(Result::ok).collect())
                        })
                        .unwrap_or_default()
                    };
                    let filtered: Vec<_> = b_list
                        .iter()
                        .enumerate()
                        .filter(|(_, (id, _, _))| read_ids.contains(id))
                        .map(|(i, item)| (i, item.clone()))
                        .collect();
                    (
                        filtered.iter().map(|(i, _)| *i).collect(),
                        filtered.into_iter().map(|(_, item)| item).collect(),
                    )
                }
                _ => ((0..b_list.len()).collect(), b_list.clone()),
            };

            let recent_book_progress = {
                let conn = db_conn_ref.borrow();
                let active_book_id = conn
                    .prepare("SELECT book_id FROM reading_progress ORDER BY last_read_at DESC")
                    .and_then(|mut stmt| {
                        let rows = stmt.query_map([], |row| row.get::<_, i64>(0))?;
                        Ok(rows
                            .filter_map(Result::ok)
                            .find(|&b_id| filtered_books.iter().any(|(id, _, _)| *id == b_id)))
                    })
                    .ok()
                    .flatten();

                active_book_id.and_then(|b_id| {
                    ebook_db::ProgressRepository::get_progress(&conn, b_id)
                        .ok()
                        .flatten()
                        .map(|(last_pos, perc, _)| {
                            let parts: Vec<&str> = last_pos.split(':').collect();
                            let chapter_idx = if parts.len() == 2 {
                                parts[0].parse::<usize>().unwrap_or(0)
                            } else {
                                0
                            };
                            (b_id, perc, chapter_idx as i32)
                        })
                })
            };

            let view = all_books_view::create_all_books_view(
                &filtered_books,
                recent_book_progress,
                mode,
                current_sort,
                current_view_mode,
                {
                    let on_open = get_cb();
                    move |idx| {
                        if let Some(&orig) = orig_indices.get(idx) {
                            on_open(orig);
                        }
                    }
                },
                {
                    let del = del_cb.clone();
                    move |id| (*del)(id)
                },
                {
                    let fav = fav_cb_getter();
                    move |id| (*fav)(id)
                },
                {
                    let sort_fn = sort_cb.clone();
                    move |m| (*sort_fn)(m)
                },
                {
                    let view_fn = view_mode_cb.clone();
                    move |m| (*view_fn)(m)
                },
            );

            if let Some(old) = stack_ref.child_by_name("all_books") {
                stack_ref.remove(&old);
            }
            stack_ref.add_named(&view, Some("all_books"));
        }));
    }

    {
        let stack_ref = views_stack.clone();
        let books_ref = app_state.books.clone();
        let query_ref = app_state.search_query.clone();
        let del_cb = on_delete_book.clone();
        let get_cb = get_open_cb.clone();
        let fav_cb_getter = get_fav_cb.clone();

        *app_state.refresh_search.borrow_mut() = Some(Rc::new(move || {
            let q_lower = query_ref.borrow().to_lowercase();
            let b_list = books_ref.borrow();

            let filtered: Vec<_> = b_list
                .iter()
                .enumerate()
                .filter(|(_, (_, _, book))| book.title.to_lowercase().contains(&q_lower))
                .map(|(i, item)| (i, item.clone()))
                .collect();

            let orig_indices: Vec<usize> = filtered.iter().map(|(i, _)| *i).collect();
            let filtered_books: Vec<_> = filtered.into_iter().map(|(_, item)| item).collect();

            let view = search::create_search_view(
                &filtered_books,
                &query_ref.borrow(),
                {
                    let on_open = get_cb();
                    move |idx| {
                        if let Some(&orig) = orig_indices.get(idx) {
                            on_open(orig);
                        }
                    }
                },
                {
                    let del = del_cb.clone();
                    move |id| (*del)(id)
                },
                {
                    let fav = fav_cb_getter();
                    move |id| (*fav)(id)
                },
            );

            if let Some(old) = stack_ref.child_by_name("search_results") {
                stack_ref.remove(&old);
            }
            stack_ref.add_named(&view, Some("search_results"));
        }));
    }

    *add_callback_cell.borrow_mut() = Some({
        let books_ref = app_state.books.clone();
        let conn_ref = app_state.db_conn.clone();
        let ref_lib = app_state.refresh_library.clone();
        let ref_all = app_state.refresh_all_books.clone();
        let ref_search = app_state.refresh_search.clone();
        let update_sb = app_state.update_sidebar.clone();

        Rc::new(move |(book, file_path)| {
            let model = ebook_core::Book::new(
                uuid::Uuid::new_v4().to_string(),
                book.title.clone(),
                book.author.clone(),
                book.format,
                file_path,
                chrono::Utc::now().timestamp(),
            );

            let conn = conn_ref.borrow();
            let inserted_id = ebook_db::BookRepository::insert_book(&conn, &model)
                .map(|_| conn.last_insert_rowid())
                .unwrap_or(0);
            drop(conn);

            books_ref.borrow_mut().push((inserted_id, false, book));
            if let Some(f) = update_sb.borrow().as_ref() {
                f();
            }

            handlers::refresh_all_views(&ref_lib, &ref_all, &ref_search, &|| {});
        })
    });

    if let Some(f) = app_state.update_sidebar.borrow().as_ref() {
        f();
    }

    let auth_view = create_auth_view(
        {
            let stack = views_stack.clone();
            let sb = sidebar_container.clone();
            let ref_lib = app_state.refresh_library.clone();
            let lbl = account_label.clone();
            let win = window.clone();
            let conn = app_state.db_conn.clone();

            move |email, password| {
                let email_saved = email.clone();
                let stack = stack.clone();
                let sb = sb.clone();
                let ref_lib = ref_lib.clone();
                let lbl = lbl.clone();
                let win = win.clone();

                regauth::auth_controller::handle_login(
                    conn.clone(),
                    email,
                    password,
                    move |username| {
                        setting::settings_storage::save_session(&email_saved);
                        lbl.set_text(&username);
                        sb.set_visible(true);
                        if let Some(f) = ref_lib.borrow().as_ref() {
                            f();
                        }
                        stack.set_visible_child_name("library");
                    },
                    move |err| {
                        let dialog = adw::AlertDialog::new(Some("Ошибка входа"), Some(err));
                        dialog.add_response("ok", "OK");
                        dialog.present(Some(&win));
                    },
                );
            }
        },
        {
            let stack = views_stack.clone();
            move || {
                stack.set_visible_child_name("register");
            }
        },
        {
            let stack = views_stack.clone();
            let sb = sidebar_container.clone();
            let ref_lib = app_state.refresh_library.clone();
            let lbl = account_label.clone();
            move || {
                setting::settings_storage::save_session("guest");
                lbl.set_text("Гость");
                sb.set_visible(true);
                if let Some(f) = ref_lib.borrow().as_ref() {
                    f();
                }
                stack.set_visible_child_name("library");
            }
        },
    );
    views_stack.add_named(&auth_view, Some("auth"));

    let register_view = create_register_view(
        {
            let stack = views_stack.clone();
            let sb = sidebar_container.clone();
            let ref_lib = app_state.refresh_library.clone();
            let lbl = account_label.clone();
            let win = window.clone();
            let conn = app_state.db_conn.clone();

            move |name, email, password| {
                let email_saved = email.clone();
                let stack = stack.clone();
                let sb = sb.clone();
                let ref_lib = ref_lib.clone();
                let lbl = lbl.clone();
                let win = win.clone();

                regauth::auth_controller::handle_register(
                    conn.clone(),
                    name,
                    email,
                    password,
                    move || {
                        setting::settings_storage::save_session(&email_saved);
                        let name_display = email_saved.split('@').next().unwrap_or(&email_saved);
                        lbl.set_text(name_display);
                        sb.set_visible(true);
                        if let Some(f) = ref_lib.borrow().as_ref() {
                            f();
                        }
                        stack.set_visible_child_name("library");
                    },
                    move |err| {
                        let dialog = adw::AlertDialog::new(Some("Ошибка регистрации"), Some(err));
                        dialog.add_response("ok", "OK");
                        dialog.present(Some(&win));
                    },
                );
            }
        },
        {
            let stack = views_stack.clone();
            move || {
                stack.set_visible_child_name("auth");
            }
        },
        {
            let stack = views_stack.clone();
            let sb = sidebar_container.clone();
            let ref_lib = app_state.refresh_library.clone();
            let lbl = account_label.clone();
            move || {
                setting::settings_storage::save_session("guest");
                lbl.set_text("Гость");
                sb.set_visible(true);
                if let Some(f) = ref_lib.borrow().as_ref() {
                    f();
                }
                stack.set_visible_child_name("library");
            }
        },
    );
    views_stack.add_named(&register_view, Some("register"));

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
