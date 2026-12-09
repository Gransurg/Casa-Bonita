use std::path::PathBuf;

use ebook_core::{
    Book, BookFormat, Chapter, CoreError, LibraryFilter, LibraryService, Note, ReadingProgress,
    ReadingService,
};

fn sample_books() -> Vec<Book> {
    let mut b1 = Book::new(
        "book-1",
        "Солярис",
        "Станислав Лем",
        BookFormat::Fb2,
        PathBuf::from("/tmp/solaris.fb2"),
        1_700_000_100,
    );
    b1.is_favorite = true;
    b1.last_opened_at = Some(1_700_000_500);

    let mut b2 = Book::new(
        "book-2",
        "Хроники с Марса",
        "Рэй Брэдбери",
        BookFormat::Epub,
        PathBuf::from("/tmp/mars.epub"),
        1_700_000_200,
    );
    b2.is_read = true;
    b2.last_opened_at = Some(1_700_000_900);

    let mut b3 = Book::new(
        "book-3",
        "Заметки о языке Rust",
        "А. И. Левин",
        BookFormat::Txt,
        PathBuf::from("/tmp/rust_notes.txt"),
        1_700_000_300,
    );
    b3.is_favorite = true;
    b3.is_read = true;

    vec![b1, b2, b3]
}

#[test]
fn library_service_filters_and_sorts_recent_books() {
    let books = sample_books();

    let all = LibraryService::filter_books(&books, LibraryFilter::All, "");
    assert_eq!(all.len(), 3);

    let favorites = LibraryService::filter_books(&books, LibraryFilter::Favorites, "");
    let fav_ids: Vec<&str> = favorites.iter().map(|b| b.id.as_str()).collect();
    assert_eq!(fav_ids, vec!["book-1", "book-3"]);

    let read = LibraryService::filter_books(&books, LibraryFilter::Read, "");
    let read_ids: Vec<&str> = read.iter().map(|b| b.id.as_str()).collect();
    assert_eq!(read_ids, vec!["book-2", "book-3"]);

    // Недавно открытые должны идти от самого свежего last_opened_at к более раннему,
    // а книги без last_opened_at в этот фильтр не попадают.
    let recent = LibraryService::filter_books(&books, LibraryFilter::Recent, "");
    let recent_ids: Vec<&str> = recent.iter().map(|b| b.id.as_str()).collect();
    assert_eq!(recent_ids, vec!["book-2", "book-1"]);

    let epubs = LibraryService::filter_books(&books, LibraryFilter::Format(BookFormat::Epub), "");
    assert_eq!(epubs.len(), 1);
    assert_eq!(epubs[0].id, "book-2");
}

#[test]
fn library_service_searches_by_title_or_author_and_mutates_state() {
    let mut books = sample_books();

    let by_author = LibraryService::filter_books(&books, LibraryFilter::All, "  брэдбери ");
    assert_eq!(by_author.len(), 1);
    assert_eq!(by_author[0].id, "book-2");

    let by_title = LibraryService::filter_books(&books, LibraryFilter::All, "СОЛЯРИС");
    assert_eq!(by_title.len(), 1);
    assert_eq!(by_title[0].id, "book-1");

    let not_found = LibraryService::filter_books(&books, LibraryFilter::All, "несуществующий");
    assert!(not_found.is_empty());

    let target = &mut books[2];
    assert_eq!(target.format.to_string(), "TXT");
    assert_eq!(target.last_opened_at, None);

    LibraryService::toggle_favorite(target);
    assert!(!target.is_favorite);

    LibraryService::toggle_read(target);
    assert!(!target.is_read);

    LibraryService::mark_opened(target, 1_700_001_000);
    assert_eq!(target.last_opened_at, Some(1_700_001_000));
}

#[test]
fn reading_service_steps_pages_clamps_bounds_and_estimates_time() {
    let initial_pct = ReadingService::calculate_percentage(2, 10).expect("valid percentage");
    assert!((initial_pct - 0.2).abs() < 1e-9);

    let mut progress = ReadingProgress::new("book-1", 0, 2, 10, initial_pct, 1_700_000_100)
        .expect("valid progress");
    progress.minutes_left_in_chapter = Some(12);
    assert_eq!(progress.percentage_percent(), 20);

    // Листаем вперёд на 3 страницы
    let forward = ReadingService::step_page(&progress, 3, 1_700_000_200)
        .expect("step forward should succeed");
    assert_eq!(forward.current_page, 5);
    assert!((forward.percentage - 0.5).abs() < 1e-9);
    assert_eq!(forward.percentage_percent(), 50);
    assert_eq!(forward.minutes_left_in_chapter, Some(12));
    assert_eq!(forward.updated_at, 1_700_000_200);

    let clamped_high = ReadingService::step_page(&forward, 99, 1_700_000_300)
        .expect("clamp to total_pages");
    assert_eq!(clamped_high.current_page, 10);
    assert!((clamped_high.percentage - 1.0).abs() < 1e-9);
    assert_eq!(clamped_high.percentage_percent(), 100);

    // Пытаемся уйти ниже 1 страницы: должно зажаться на 1 странице (10%)
    let clamped_low = ReadingService::step_page(&clamped_high, -100, 1_700_000_400)
        .expect("clamp to page 1");
    assert_eq!(clamped_low.current_page, 1);
    assert!((clamped_low.percentage - 0.1).abs() < 1e-9);

    assert_eq!(ReadingService::estimate_minutes_left(5, 25), Some(3));
    assert_eq!(ReadingService::estimate_minutes_left(0, 25), Some(0));
    assert_eq!(ReadingService::estimate_minutes_left(5, 0), Some(0));
}

#[test]
fn reading_progress_and_service_reject_invalid_inputs_and_format_errors() {
    assert!(matches!(
        ReadingProgress::new("b1", 0, 11, 10, 0.5, 100),
        Err(CoreError::InvalidProgress(_))
    ));
    assert!(matches!(
        ReadingProgress::new("b1", 0, 1, 10, -0.1, 100),
        Err(CoreError::InvalidProgress(_))
    ));
    assert!(matches!(
        ReadingProgress::new("b1", 0, 1, 10, 1.5, 100),
        Err(CoreError::InvalidProgress(_))
    ));
    assert!(matches!(
        ReadingProgress::new("b1", 0, 1, 10, f64::NAN, 100),
        Err(CoreError::InvalidProgress(_))
    ));

    let zero_pages_progress =
        ReadingProgress::new("b1", 0, 0, 0, 0.0, 100).expect("0/0 is allowed at construction");
    assert!(matches!(
        ReadingService::step_page(&zero_pages_progress, 1, 200),
        Err(CoreError::InvalidProgress(_))
    ));
    assert!(matches!(
        ReadingService::calculate_percentage(1, 0),
        Err(CoreError::InvalidProgress(_))
    ));
    assert!(matches!(
        ReadingService::calculate_percentage(6, 5),
        Err(CoreError::InvalidProgress(_))
    ));

    let err_msg = CoreError::BookNotFound("42".into()).to_string();
    assert!(err_msg.contains("42"));
    assert!(CoreError::ChapterNotFound("ch-1".into())
        .to_string()
        .contains("ch-1"));
    assert!(CoreError::NoteNotFound("n-1".into())
        .to_string()
        .contains("n-1"));
    assert!(CoreError::InvalidInput("bad".into())
        .to_string()
        .contains("bad"));
    assert!(CoreError::StorageError("io".into())
        .to_string()
        .contains("io"));
    assert!(CoreError::ParseError("xml".into())
        .to_string()
        .contains("xml"));
}

#[test]
fn chapter_and_note_models_initialize_expected_fields() {
    let mut chapter = Chapter::new("ch-1", "book-1", 0, "Вступление");
    assert!(!chapter.is_done);
    assert!(!chapter.is_current);
    assert_eq!(chapter.href, None);
    chapter.href = Some("chapter01.xhtml".into());
    chapter.is_current = true;
    assert_eq!(chapter.href.as_deref(), Some("chapter01.xhtml"));
    assert!(chapter.is_current);

    let mut note = Note::new("note-1", "book-1", "Важная мысль", 1_700_000_123);
    assert_eq!(note.chapter_title, None);
    assert_eq!(note.page, None);
    assert_eq!(note.updated_at, None);
    note.chapter_title = Some("Глава 1".into());
    note.page = Some(14);
    note.updated_at = Some(1_700_000_200);
    assert_eq!(note.page, Some(14));
    assert_eq!(note.updated_at, Some(1_700_000_200));
}
