use crate::error::{CoreError, CoreResult};

#[derive(Debug, Clone, PartialEq)]
pub struct ReadingProgress {
    pub book_id: String,
    pub chapter_index: usize,
    pub current_page: u32,
    pub total_pages: u32,
    /// Доля прочитанного от всей книги в диапазоне `0.0..=1.0`.
    pub percentage: f64,
    pub minutes_left_in_chapter: Option<u32>,
    pub updated_at: i64,
}

impl ReadingProgress {
    pub fn new(
        book_id: impl Into<String>,
        chapter_index: usize,
        current_page: u32,
        total_pages: u32,
        percentage: f64,
        updated_at: i64,
    ) -> CoreResult<Self> {
        if total_pages > 0 && current_page > total_pages {
            return Err(CoreError::InvalidProgress(format!(
                "текущая страница ({current_page}) больше общего числа страниц ({total_pages})"
            )));
        }

        if !(0.0..=1.0).contains(&percentage) || percentage.is_nan() {
            return Err(CoreError::InvalidProgress(format!(
                "процент чтения ({percentage}) должен быть в диапазоне 0.0..=1.0"
            )));
        }

        Ok(Self {
            book_id: book_id.into(),
            chapter_index,
            current_page,
            total_pages,
            percentage,
            minutes_left_in_chapter: None,
            updated_at,
        })
    }

    pub fn percentage_percent(&self) -> u8 {
        (self.percentage * 100.0).round().clamp(0.0, 100.0) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_accepts_valid_progress_and_rounds_percentage() {
        let p = ReadingProgress::new("book-1", 2, 5, 20, 0.254, 1_700_000_000).unwrap();
        assert_eq!(p.book_id, "book-1");
        assert_eq!(p.chapter_index, 2);
        assert_eq!(p.current_page, 5);
        assert_eq!(p.total_pages, 20);
        assert_eq!(p.minutes_left_in_chapter, None);
        assert_eq!(p.updated_at, 1_700_000_000);
        assert_eq!(p.percentage_percent(), 25);

        let p_round_up = ReadingProgress::new("book-1", 2, 10, 20, 0.256, 1_700_000_100).unwrap();
        assert_eq!(p_round_up.percentage_percent(), 26);
    }

    #[test]
    fn new_rejects_out_of_range_page_or_percentage() {
        let err_page = ReadingProgress::new("book-1", 0, 11, 10, 0.5, 1_700_000_000);
        assert!(matches!(err_page, Err(CoreError::InvalidProgress(_))));

        let err_neg = ReadingProgress::new("book-1", 0, 1, 10, -0.01, 1_700_000_000);
        assert!(matches!(err_neg, Err(CoreError::InvalidProgress(_))));

        let err_over = ReadingProgress::new("book-1", 0, 1, 10, 1.01, 1_700_000_000);
        assert!(matches!(err_over, Err(CoreError::InvalidProgress(_))));

        let err_nan = ReadingProgress::new("book-1", 0, 1, 10, f64::NAN, 1_700_000_000);
        assert!(matches!(err_nan, Err(CoreError::InvalidProgress(_))));
    }
}
