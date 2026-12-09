use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use ebook_core::BookFormat;
use ebook_db::ProgressRepository;
use ebook_parsers::{ParsedBook, ParsedChapter};
use ebook_ui::reader_zone::reader_state::ReaderState;
use ebook_ui::setting::{
    load_appearance_settings, save_appearance_settings, AppearanceSettings, LineWidthMode,
    ReadingTheme,
};
use rusqlite::Connection;

static COUNTER: AtomicU64 = AtomicU64::new(0);
static ENV_MUTEX: Mutex<()> = Mutex::new(());

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("casa_bonita_ui_{prefix}_{pid}_{id}"));
        fs::create_dir_all(&path).expect("failed to create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn make_parsed_book(
    title: &str,
    author: &str,
    format: BookFormat,
    chapters_count: usize,
) -> ParsedBook {
    let chapters = (0..chapters_count)
        .map(|i| ParsedChapter {
            index: i,
            title: format!("Глава {}", i + 1),
            href: None,
            content: "Текст главы ".repeat(20),
        })
        .collect();

    ParsedBook {
        title: title.to_string(),
        author: author.to_string(),
        language: Some("ru".to_string()),
        format,
        chapters,
        cover: None,
    }
}

fn setup_test_db() -> Connection {
    let conn = Connection::open_in_memory().expect("failed to open in-memory sqlite");
    conn.execute_batch(
        r#"
        CREATE TABLE books (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id INTEGER,
            title TEXT NOT NULL,
            author TEXT,
            file_path TEXT NOT NULL UNIQUE,
            format TEXT NOT NULL,
            cover_image_path TEXT,
            is_favorite INTEGER NOT NULL DEFAULT 0,
            is_finished INTEGER NOT NULL DEFAULT 0,
            added_at datetime DEFAULT CURRENT_TIMESTAMP
        );
        CREATE TABLE reading_progress (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            book_id INTEGER NOT NULL UNIQUE,
            last_position TEXT NOT NULL,
            percentage REAL NOT NULL,
            last_read_at datetime NOT NULL,
            total_time_spent INTEGER NOT NULL DEFAULT 0
        );
        "#,
    )
    .expect("failed to create test schema");
    conn
}

#[test]
fn settings_roundtrip_and_clamping_in_isolated_config_dir() {
    let _lock = ENV_MUTEX.lock().expect("lock env mutex");
    let temp_dir = TempDirGuard::new("settings");
    let prev_xdg = std::env::var_os("XDG_CONFIG_HOME");

    std::env::set_var("XDG_CONFIG_HOME", temp_dir.path());

    let custom = AppearanceSettings {
        theme: ReadingTheme::Sepia,
        font_family: "Georgia".to_string(),
        font_size_px: 24,
        line_width: LineWidthMode::Wide,
    };
    save_appearance_settings(&custom);
    assert_eq!(load_appearance_settings(), custom);

    let conf_path = temp_dir.path().join("casa-bonita").join("appearance.conf");
    fs::write(
        &conf_path,
        "theme=dark\nfont_size_px=999\nline_width=compact\n",
    )
    .expect("write conf");
    let clamped = load_appearance_settings();
    assert_eq!(clamped.theme, ReadingTheme::Dark);
    assert_eq!(clamped.font_size_px, 36);
    assert_eq!(clamped.line_width, LineWidthMode::Compact);

    if let Some(val) = prev_xdg {
        std::env::set_var("XDG_CONFIG_HOME", val);
    } else {
        std::env::remove_var("XDG_CONFIG_HOME");
    }
}

#[test]
fn reader_state_restores_progress_computes_percentage_and_saves() {
    let conn = setup_test_db();
    conn.execute(
        "INSERT INTO books (id, title, file_path, format) VALUES (1, 'Книга', '/k.epub', 'EPUB')",
        [],
    )
    .expect("insert book");
    ProgressRepository::save_progress(&conn, 1, "1:2", 50.0, 60).expect("seed progress");

    let book = make_parsed_book("Книга", "Автор", BookFormat::Epub, 4);
    let db_rc = std::rc::Rc::new(std::cell::RefCell::new(conn));
    let app_rc = std::rc::Rc::new(std::cell::RefCell::new(AppearanceSettings::default()));

    let state = ReaderState::new(&book, 1, db_rc.clone(), app_rc);
    assert_eq!(*state.current_chapter_idx.borrow(), 1);
    assert_eq!(*state.current_page_idx.borrow(), 2);

    let pct = state.compute_percentage(5);
    assert!((pct - 40.0).abs() < 1e-9);

    *state.current_page_idx.borrow_mut() = 4;
    state.save(5);

    let conn_ref = db_rc.borrow();
    let (pos, saved_pct, _) = ProgressRepository::get_progress(&conn_ref, 1)
        .expect("get progress")
        .expect("progress exists");
    assert_eq!(pos, "1:4");
    assert!((saved_pct - 50.0).abs() < 1e-9);
}
