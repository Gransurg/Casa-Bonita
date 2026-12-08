use std::cell::RefCell;
use std::rc::Rc;

pub struct AppState {
    pub db_conn: Rc<RefCell<rusqlite::Connection>>,
    pub books: Rc<RefCell<Vec<(i64, bool, ebook_parsers::ParsedBook)>>>,
    pub appearance_state: Rc<RefCell<crate::setting::AppearanceSettings>>,
    pub search_query: Rc<RefCell<String>>,
    pub active_filter_mode: Rc<RefCell<&'static str>>,
    pub sort_mode: Rc<RefCell<crate::filters::SortMode>>,
    pub books_view_mode: Rc<RefCell<crate::filters::BooksViewMode>>,
    pub selected_sidebar_idx: Rc<RefCell<i32>>,
    
    pub refresh_library: Rc<RefCell<Option<Rc<dyn Fn()>>>>,
    pub refresh_all_books: Rc<RefCell<Option<Rc<dyn Fn()>>>>,
    pub refresh_search: Rc<RefCell<Option<Rc<dyn Fn()>>>>,
    pub update_sidebar: Rc<RefCell<Option<Rc<dyn Fn()>>>>,
    pub refresh_reader: Rc<RefCell<Option<Rc<dyn Fn()>>>>,
    pub active_reader_jump: Rc<RefCell<Option<(i64, Rc<dyn Fn(usize, usize, Option<String>)>)>>>,
}

impl AppState {
    pub fn new(db_conn: rusqlite::Connection) -> Self {
        let appearance_settings = crate::setting::load_appearance_settings();
        let loaded_books = crate::handlers::load_books_from_db(&db_conn);

        Self {
            db_conn: Rc::new(RefCell::new(db_conn)),
            books: Rc::new(RefCell::new(loaded_books)),
            appearance_state: Rc::new(RefCell::new(appearance_settings)),
            search_query: Rc::new(RefCell::new(String::new())),
            active_filter_mode: Rc::new(RefCell::new("all")),
            sort_mode: Rc::new(RefCell::new(crate::filters::SortMode::AddedDesc)),
            books_view_mode: Rc::new(RefCell::new(crate::filters::BooksViewMode::GridAll)),
            selected_sidebar_idx: Rc::new(RefCell::new(1)),
            refresh_library: Rc::new(RefCell::new(None)),
            refresh_all_books: Rc::new(RefCell::new(None)),
            refresh_search: Rc::new(RefCell::new(None)),
            update_sidebar: Rc::new(RefCell::new(None)),
            refresh_reader: Rc::new(RefCell::new(None)),
            active_reader_jump: Rc::new(RefCell::new(None)),
        }
    }
}
