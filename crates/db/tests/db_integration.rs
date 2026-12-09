use std::path::PathBuf;

use ebook_core::{Book, BookFormat};
use ebook_db::{
    AnnotationRepository, BookRepository, ProgressRepository, UserRepository,
};
use rusqlite::{Connection, Error as SqliteError, ErrorCode};

mod embedded_migrations {
    use refinery::embed_migrations;
    embed_migrations!("../../migrations");
}

fn setup_memory_db() -> Connection {
    let mut conn = Connection::open_in_memory().expect("failed to open in-memory sqlite db");
    conn.execute_batch("PRAGMA foreign_keys = ON;")
        .expect("failed to enable foreign keys");
    embedded_migrations::migrations::runner()
        .run(&mut conn)
        .expect("failed to run migrations");
    conn
}

fn sample_book(title: &str, author: &str, format: BookFormat, file_path: &str) -> Book {
    Book::new(
        "unused-id",
        title,
        author,
        format,
        PathBuf::from(file_path),
        1_700_000_000,
    )
}

#[test]
fn migrations_create_expected_tables() {
    let conn = setup_memory_db();

    let tables: Vec<String> = {
        let mut stmt = conn
            .prepare(
                "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
            )
            .expect("prepare sqlite_master");
        stmt.query_map([], |row| row.get(0))
            .expect("query tables")
            .filter_map(Result::ok)
            .collect()
    };

    for expected in ["Users", "books", "annotations", "reading_progress", "refinery_schema_history"] {
        assert!(
            tables.iter().any(|t| t == expected),
            "expected table '{expected}' to exist, got: {tables:?}"
        );
    }
}

#[test]
fn user_repository_inserts_finds_and_enforces_unique_username() {
    let conn = setup_memory_db();

    assert!(UserRepository::find_by_username(&conn, "reader@example.com")
        .expect("query missing user")
        .is_none());

    let user_id = UserRepository::insert_user(&conn, "reader@example.com", "$2b$04$hash1")
        .expect("insert user");
    assert!(user_id > 0);

    let found = UserRepository::find_by_username(&conn, "reader@example.com")
        .expect("query existing user")
        .expect("user should be Some");
    assert_eq!(found.id, user_id);
    assert_eq!(found.username, "reader@example.com");
    assert_eq!(found.password_hash, "$2b$04$hash1");
    assert!(!found.created_at.is_empty());

    let err = UserRepository::insert_user(&conn, "reader@example.com", "$2b$04$hash2")
        .expect_err("duplicate username should fail");
    assert!(matches!(
        err,
        SqliteError::SqliteFailure(
            rusqlite::ffi::Error {
                code: ErrorCode::ConstraintViolation,
                ..
            },
            _
        )
    ));
}

#[test]
fn book_repository_inserts_ignores_duplicate_path_and_loads_books() {
    let conn = setup_memory_db();

    let b1 = sample_book("Книга 1", "Автор 1", BookFormat::Epub, "/books/one.epub");
    let b2 = sample_book("Книга 2", "Автор 2", BookFormat::Fb2, "/books/two.fb2");
    let b3 = sample_book("Книга 3", "", BookFormat::Txt, "/books/three.txt");

    BookRepository::insert_book(&conn, &b1).expect("insert b1");
    BookRepository::insert_book(&conn, &b2).expect("insert b2");
    BookRepository::insert_book(&conn, &b3).expect("insert b3");

    // Повторная вставка с тем же file_path должна быть проигнорирована
    let b1_dup = sample_book("Другое имя", "Другой автор", BookFormat::Epub, "/books/one.epub");
    BookRepository::insert_book(&conn, &b1_dup).expect("insert duplicate path");

    let loaded = BookRepository::get_all_books(&conn).expect("get_all_books");
    assert_eq!(loaded.len(), 3);
    assert_eq!(loaded[0].title, "Книга 1");
    assert_eq!(loaded[0].format, BookFormat::Epub);
    assert_eq!(loaded[1].format, BookFormat::Fb2);
    assert_eq!(loaded[2].format, BookFormat::Txt);
    assert_eq!(loaded[2].author, "");
}

#[test]
fn progress_repository_inserts_and_updates_on_conflict() {
    let conn = setup_memory_db();
    BookRepository::insert_book(
        &conn,
        &sample_book("Тест", "Автор", BookFormat::Txt, "/books/test.txt"),
    )
    .expect("insert book");
    let book_id = conn.last_insert_rowid();

    assert!(ProgressRepository::get_progress(&conn, book_id)
        .expect("get initial progress")
        .is_none());

    ProgressRepository::save_progress(&conn, book_id, "0:1", 25.0, 120)
        .expect("save initial progress");

    let (pos1, pct1, time1) = ProgressRepository::get_progress(&conn, book_id)
        .expect("get progress after first save")
        .expect("progress should exist");
    assert_eq!(pos1, "0:1");
    assert!((pct1 - 25.0).abs() < 1e-9);
    assert_eq!(time1, 120);

    // Обновление той же книги должно перезаписать позицию и процент, но сложить total_time_spent
    ProgressRepository::save_progress(&conn, book_id, "2:4", 60.5, 180)
        .expect("update progress on conflict");

    let (pos2, pct2, time2) = ProgressRepository::get_progress(&conn, book_id)
        .expect("get progress after update")
        .expect("progress should exist");
    assert_eq!(pos2, "2:4");
    assert!((pct2 - 60.5).abs() < 1e-9);
    assert_eq!(time2, 300);
}

#[test]
fn annotation_repository_inserts_lists_in_reverse_order_and_deletes() {
    let conn = setup_memory_db();
    BookRepository::insert_book(
        &conn,
        &sample_book("Заметки", "Автор", BookFormat::Fb2, "/books/notes.fb2"),
    )
    .expect("insert book");
    let book_id = conn.last_insert_rowid();

    let id_highlight = AnnotationRepository::insert_note(
        &conn,
        book_id,
        0,
        2,
        Some("  Выделенная цитата  "),
        Some("   "),
    )
    .expect("insert highlight");

    let id_note = AnnotationRepository::insert_note(
        &conn,
        book_id,
        1,
        5,
        Some("Фраза из главы"),
        Some("  Моя заметка  "),
    )
    .expect("insert note");

    let notes = AnnotationRepository::get_notes_by_book(&conn, book_id).expect("get_notes_by_book");
    assert_eq!(notes.len(), 2);

    // Сортировка по id DESC: сначала последняя добавленная заметка
    assert_eq!(notes[0].id, id_note);
    assert_eq!(notes[0].annotation_type, "note");
    assert_eq!(notes[0].text_content.as_deref(), Some("Фраза из главы"));
    assert_eq!(notes[0].note_content.as_deref(), Some("Моя заметка"));
    assert_eq!(notes[0].chapter_index, 1);
    assert_eq!(notes[0].page_index, 5);

    assert_eq!(notes[1].id, id_highlight);
    assert_eq!(notes[1].annotation_type, "highlight");
    assert_eq!(notes[1].text_content.as_deref(), Some("Выделенная цитата"));
    assert_eq!(notes[1].note_content, None);

    AnnotationRepository::delete_by_id(&conn, id_note).expect("delete_by_id");
    let after_delete =
        AnnotationRepository::get_notes_by_book(&conn, book_id).expect("get after delete");
    assert_eq!(after_delete.len(), 1);
    assert_eq!(after_delete[0].id, id_highlight);
}

#[test]
fn deleting_book_and_user_cascades_related_rows() {
    let conn = setup_memory_db();

    let user_id = UserRepository::insert_user(&conn, "cascade@example.com", "hash")
        .expect("insert user");
    BookRepository::insert_book(
        &conn,
        &sample_book("Каскад", "Автор", BookFormat::Epub, "/books/cascade.epub"),
    )
    .expect("insert book");
    let book_id = conn.last_insert_rowid();

    conn.execute(
        "UPDATE books SET user_id = ?1 WHERE id = ?2",
        rusqlite::params![user_id, book_id],
    )
    .expect("link book to user");

    ProgressRepository::save_progress(&conn, book_id, "0:0", 10.0, 30).expect("save progress");
    AnnotationRepository::insert_note(&conn, book_id, 0, 0, Some("Цитата"), Some("Заметка"))
        .expect("insert note");

    // Удаление книги должно удалить прогресс и аннотации
    conn.execute("DELETE FROM books WHERE id = ?1", rusqlite::params![book_id])
        .expect("delete book");

    let progress_cnt: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM reading_progress WHERE book_id = ?1",
            rusqlite::params![book_id],
            |r| r.get(0),
        )
        .expect("count progress");
    let ann_cnt: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM annotations WHERE book_id = ?1",
            rusqlite::params![book_id],
            |r| r.get(0),
        )
        .expect("count annotations");
    assert_eq!(progress_cnt, 0);
    assert_eq!(ann_cnt, 0);

    BookRepository::insert_book(
        &conn,
        &sample_book("Каскад 2", "Автор", BookFormat::Epub, "/books/cascade2.epub"),
    )
    .expect("insert book 2");
    let book2_id = conn.last_insert_rowid();
    conn.execute(
        "UPDATE books SET user_id = ?1 WHERE id = ?2",
        rusqlite::params![user_id, book2_id],
    )
    .expect("link book 2");

    conn.execute("DELETE FROM Users WHERE id = ?1", rusqlite::params![user_id])
        .expect("delete user");

    let books_cnt: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM books WHERE id = ?1",
            rusqlite::params![book2_id],
            |r| r.get(0),
        )
        .expect("count books");
    assert_eq!(books_cnt, 0);
}
