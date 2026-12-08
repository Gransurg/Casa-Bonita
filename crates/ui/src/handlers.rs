use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use ebook_parsers::BookParser;

pub fn load_added_timestamps(conn: &rusqlite::Connection) -> HashMap<i64, i64> {
    let mut map = HashMap::new();
    let sql = "SELECT id, COALESCE(CAST(strftime('%s', added_at) AS INTEGER), id) FROM books";

    match conn.prepare(sql) {
        Ok(mut stmt) => {
            if let Ok(rows) = stmt.query_map([], |row| {
                let id: i64 = row.get(0)?;
                let added_ts: i64 = row.get(1)?;
                Ok((id, added_ts))
            }) {
                for item in rows.flatten() {
                    map.insert(item.0, item.1);
                }
            }
        }
        Err(err) => {
            eprintln!("Ошибка чтения дат добавления книг из базы: {err}");
        }
    }

    map
}

pub fn load_books_from_db(conn: &rusqlite::Connection) -> Vec<(i64, bool, ebook_parsers::ParsedBook)> {
    let mut parsed_books = Vec::new();
    let book_models = match ebook_db::BookRepository::get_all_books(conn) {
        Ok(models) => models,
        Err(err) => {
            eprintln!("Ошибка загрузки книг из базы: {err}");
            return Vec::new();
        }
    };

    let epub_parser = ebook_parsers::EpubParser::new();
    let fb2_parser = ebook_parsers::Fb2Parser::new();
    let txt_parser = ebook_parsers::TxtParser::new();

    for m in book_models {
        let file_path_str = m.file_path.to_string_lossy();
        let (book_id, is_favorite): (i64, i64) = match conn.query_row(
            "SELECT id, is_favorite FROM books WHERE file_path = ?1",
            rusqlite::params![file_path_str.as_ref()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ) {
            Ok(val) => val,
            Err(err) => {
                eprintln!("Не удалось получить данные по пути {}: {err}", m.file_path.display());
                continue;
            }
        };

        let mut parsed_ok = false;

        if epub_parser.can_parse(&m.file_path) {
            if let Ok(parsed) = epub_parser.parse(&m.file_path) {
                parsed_books.push((book_id, is_favorite != 0, parsed));
                parsed_ok = true;
            }
        }

        if !parsed_ok && fb2_parser.can_parse(&m.file_path) {
            if let Ok(parsed) = fb2_parser.parse(&m.file_path) {
                parsed_books.push((book_id, is_favorite != 0, parsed));
                parsed_ok = true;
            }
        }

        if !parsed_ok {
            if let Ok(parsed) = txt_parser.parse(&m.file_path) {
                parsed_books.push((book_id, is_favorite != 0, parsed));
            } else {
                eprintln!("[Load Error] Не удалось определить формат файла: {}", m.file_path.display());
            }
        }
    }
    parsed_books
}

pub fn refresh_all_views(
    refresh_library: &Rc<RefCell<Option<Rc<dyn Fn()>>>>,
    refresh_all_books: &Rc<RefCell<Option<Rc<dyn Fn()>>>>,
    refresh_search: &Rc<RefCell<Option<Rc<dyn Fn()>>>>,
    update_sidebar: &impl Fn(),
) {
    if let Some(f) = refresh_library.borrow().as_ref() { f(); }
    if let Some(f) = refresh_all_books.borrow().as_ref() { f(); }
    if let Some(f) = refresh_search.borrow().as_ref() { f(); }
    update_sidebar();
}
