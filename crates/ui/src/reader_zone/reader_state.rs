use ebook_parsers::ParsedBook;
use rusqlite::Connection;
use std::cell::RefCell;
use std::rc::Rc;

use crate::setting::AppearanceSettings;

pub struct ReaderState {
    pub book_id: i64,
    pub db_conn: Rc<RefCell<Connection>>,
    pub current_chapter_idx: Rc<RefCell<usize>>,
    pub current_page_idx: Rc<RefCell<usize>>,
    pub total_chapters: usize,
    pub is_txt: bool,
    pub appearance: Rc<RefCell<AppearanceSettings>>,
}

impl ReaderState {
    pub fn new(
        book: &ParsedBook,
        book_id: i64,
        db_conn: Rc<RefCell<Connection>>,
        appearance: Rc<RefCell<AppearanceSettings>>,
    ) -> Self {
        let mut initial_chapter = 0_usize;
        let mut initial_page = 0_usize;

        {
            let conn = db_conn.borrow();
            if let Ok(Some((last_pos, _, _))) =
                ebook_db::ProgressRepository::get_progress(&conn, book_id)
            {
                let parts: Vec<&str> = last_pos.split(':').collect();
                if parts.len() == 2 {
                    if let (Ok(ch), Ok(pg)) = (parts[0].parse::<usize>(), parts[1].parse::<usize>())
                    {
                        if ch < book.chapters.len() {
                            initial_chapter = ch;
                            initial_page = pg;
                        }
                    }
                }
            }
        }

        let is_txt = matches!(book.format, ebook_core::BookFormat::Txt);

        Self {
            book_id,
            db_conn,
            current_chapter_idx: Rc::new(RefCell::new(initial_chapter)),
            current_page_idx: Rc::new(RefCell::new(initial_page)),
            total_chapters: book.chapters.len(),
            is_txt,
            appearance,
        }
    }

    pub fn compute_percentage(&self, total_pages: usize) -> f64 {
        let ch = *self.current_chapter_idx.borrow();
        let pg = *self.current_page_idx.borrow();
        let pages_len = total_pages.max(1);

        if self.is_txt {
            if pages_len <= 1 {
                0.0
            } else {
                ((pg as f64 / (pages_len - 1) as f64) * 100.0).clamp(0.0, 100.0)
            }
        } else {
            let total_ch = self.total_chapters.max(1);
            let chapter_fraction = ch as f64 / total_ch as f64;
            let page_fraction = ((pg as f64 + 1.0) / (pages_len as f64)) / total_ch as f64;
            ((chapter_fraction + page_fraction) * 100.0).clamp(0.0, 100.0)
        }
    }

    pub fn save(&self, total_pages: usize) {
        let ch = *self.current_chapter_idx.borrow();
        let pg = *self.current_page_idx.borrow();
        let pos_str = format!("{}:{}", ch, pg);
        let percentage = self.compute_percentage(total_pages);

        let conn = self.db_conn.borrow();
        let _ = ebook_db::ProgressRepository::save_progress(
            &conn,
            self.book_id,
            &pos_str,
            percentage,
            ch as i64,
        );
    }
}
