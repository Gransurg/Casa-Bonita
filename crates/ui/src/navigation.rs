use std::rc::Rc;
use gtk4::Stack;
use crate::filters::SortMode;
use crate::views;

pub fn setup_navigation(
    views_stack: &Stack,
    state: &crate::state::AppState,
    _add_callback_cell: Rc<std::cell::RefCell<Option<Rc<dyn Fn((ebook_parsers::ParsedBook, std::path::PathBuf))>>>>,
    _on_delete_book: Rc<dyn Fn(i64)>,
    _get_fav_cb: impl Fn() -> Rc<dyn Fn(i64)> + 'static,
    _get_open_cb: impl Fn() -> Rc<dyn Fn(usize)> + 'static,
) -> Rc<dyn Fn(&'static str)> {
    let stack_ref = views_stack.clone();
    let filter_mode_ref = state.active_filter_mode.clone();
    let selected_idx_ref = state.selected_sidebar_idx.clone();
    let refresh_all_cell = state.refresh_all_books.clone();
    let refresh_lib_cell = state.refresh_library.clone();
    let update_sb_cell = state.update_sidebar.clone();

    Rc::new(move |nav_id: &'static str| {
        match nav_id {
            "home" | "recent" => {
                *selected_idx_ref.borrow_mut() = if nav_id == "recent" { 1 } else { 0 };
                if let Some(refresh) = refresh_lib_cell.borrow().as_ref() {
                    refresh();
                }
                stack_ref.set_visible_child_name("library");
            }
            "all" | "favorite" | "read" => {
                let idx = match nav_id {
                    "all" => 0,
                    "favorite" => 2,
                    "read" => 3,
                    _ => 0,
                };
                *selected_idx_ref.borrow_mut() = idx;
                *filter_mode_ref.borrow_mut() = nav_id;
                if let Some(refresh) = refresh_all_cell.borrow().as_ref() {
                    refresh();
                }
                stack_ref.set_visible_child_name("all_books");
            }
            _ => return,
        }

        if let Some(update_sb) = update_sb_cell.borrow().as_ref() {
            update_sb();
        }
    })
}

pub fn init_library_refresh(
    views_stack: &Stack,
    state: &crate::state::AppState,
    on_delete_book: Rc<dyn Fn(i64)>,
    get_fav_cb: impl Fn() -> Rc<dyn Fn(i64)> + 'static,
    _get_open_cb: impl Fn() -> Rc<dyn Fn(usize)> + 'static,
    on_sort_change: Rc<dyn Fn(SortMode)>,
) -> Rc<dyn Fn(Rc<dyn Fn(usize)>)> {
    let stack_ref = views_stack.clone();
    let books_ref = state.books.clone();
    let db_conn_ref = state.db_conn.clone();
    let sort_mode_ref = state.sort_mode.clone();

    Rc::new(move |on_open_book_cb: Rc<dyn Fn(usize)>| {
        let b_list = books_ref.borrow();
        let current_sort = *sort_mode_ref.borrow();
        let mut active_idx = 0;
        let mut active_progress = None;

        let active_book_id = {
            let conn = db_conn_ref.borrow();
            let mut stmt = match conn.prepare("SELECT book_id FROM reading_progress ORDER BY last_read_at DESC") {
                Ok(s) => s,
                Err(_) => return,
            };
            let ids_iter = stmt.query_map([], |row| row.get::<_, i64>(0)).unwrap();
            let x = ids_iter
                .filter_map(Result::ok)
                .find(|&b_id| b_list.iter().any(|(id, _, _)| *id == b_id));
            x
        };

        if let Some(b_id) = active_book_id {
            if let Some(pos) = b_list.iter().position(|(id, _, _)| *id == b_id) {
                active_idx = pos;
                let conn = db_conn_ref.borrow();
                if let Ok(Some((last_pos, percentage, _))) = ebook_db::ProgressRepository::get_progress(&conn, b_id) {
                    let parts: Vec<&str> = last_pos.split(':').collect();
                    let chapter_idx = if parts.len() == 2 { parts[0].parse::<usize>().unwrap_or(0) } else { 0 };
                    active_progress = Some((percentage, chapter_idx as i32));
                }
            }
        }

        let del_cb_inner = on_delete_book.clone();
        let fav_cb_inner = get_fav_cb();
        let sort_cb_inner = on_sort_change.clone();

        let library_view = views::create_library_view(
            &b_list,
            active_progress,
            active_idx,
            current_sort,
            move |idx| {
                on_open_book_cb(idx);
            },
            move |id| {
                (*del_cb_inner)(id);
            },
            move |id| {
                (*fav_cb_inner)(id);
            },
            move |mode| {
                (*sort_cb_inner)(mode);
            },
        );

        if let Some(old_library) = stack_ref.child_by_name("library") {
            stack_ref.remove(&old_library);
        }

        stack_ref.add_named(&library_view, Some("library"));
    })
}
