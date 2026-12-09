use crate::error::{CoreError, CoreResult};
use crate::models::ReadingProgress;

pub struct ReadingService;

impl ReadingService {
    /// Перелистывает на `delta` страниц (положительное число — вперёд, отрицательное — назад)
    /// и пересчитывает прогресс.
    pub fn step_page(
        progress: &ReadingProgress,
        delta: i32,
        updated_at: i64,
    ) -> CoreResult<ReadingProgress> {
        if progress.total_pages == 0 {
            return Err(CoreError::InvalidProgress(
                "невозможно перелистнуть страницу при нулевом общем числе страниц".into(),
            ));
        }

        let current = progress.current_page as i64 + delta as i64;
        let clamped_page = current.clamp(1, progress.total_pages as i64) as u32;
        let percentage = Self::calculate_percentage(clamped_page, progress.total_pages)?;

        let mut updated = ReadingProgress::new(
            progress.book_id.clone(),
            progress.chapter_index,
            clamped_page,
            progress.total_pages,
            percentage,
            updated_at,
        )?;
        updated.minutes_left_in_chapter = progress.minutes_left_in_chapter;

        Ok(updated)
    }

    /// Вычисляет долю прочитанного в диапазоне `0.0..=1.0` по текущей и общей страницам.
    pub fn calculate_percentage(current_page: u32, total_pages: u32) -> CoreResult<f64> {
        if total_pages == 0 {
            return Err(CoreError::InvalidProgress(
                "общее число страниц должно быть больше нуля".into(),
            ));
        }
        if current_page > total_pages {
            return Err(CoreError::InvalidProgress(format!(
                "текущая страница ({current_page}) больше общего числа страниц ({total_pages})"
            )));
        }

        let ratio = current_page as f64 / total_pages as f64;
        Ok(ratio.clamp(0.0, 1.0))
    }

    /// Оценивает примерное число минут до конца главы.
    pub fn estimate_minutes_left(pages_left: u32, seconds_per_page: u32) -> Option<u32> {
        if pages_left == 0 || seconds_per_page == 0 {
            return Some(0);
        }

        let total_seconds = pages_left.saturating_mul(seconds_per_page);
        let minutes = (total_seconds + 59) / 60; // округление вверх до целых минут
        Some(minutes.max(1))
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculate_percentage_handles_valid_and_invalid_inputs() {
        let ratio = ReadingService::calculate_percentage(5, 20).unwrap();
        assert!((ratio - 0.25).abs() < f64::EPSILON);

        let err_zero = ReadingService::calculate_percentage(1, 0);
        assert!(matches!(err_zero, Err(CoreError::InvalidProgress(_))));

        let err_gt = ReadingService::calculate_percentage(21, 20);
        assert!(matches!(err_gt, Err(CoreError::InvalidProgress(_))));
    }

    #[test]
    fn step_page_clamps_bounds_and_preserves_minutes_left() {
        let mut initial = ReadingProgress::new("book-42", 1, 5, 10, 0.5, 1_700_000_000).unwrap();
        initial.minutes_left_in_chapter = Some(12);

        let forward = ReadingService::step_page(&initial, 3, 1_700_000_010).unwrap();
        assert_eq!(forward.current_page, 8);
        assert!((forward.percentage - 0.8).abs() < f64::EPSILON);
        assert_eq!(forward.minutes_left_in_chapter, Some(12));
        assert_eq!(forward.updated_at, 1_700_000_010);

        let clamped_end = ReadingService::step_page(&initial, 50, 1_700_000_020).unwrap();
        assert_eq!(clamped_end.current_page, 10);
        assert!((clamped_end.percentage - 1.0).abs() < f64::EPSILON);

        let clamped_start = ReadingService::step_page(&initial, -50, 1_700_000_030).unwrap();
        assert_eq!(clamped_start.current_page, 1);
        assert!((clamped_start.percentage - 0.1).abs() < f64::EPSILON);

        let zero_total = ReadingProgress::new("book-42", 1, 0, 0, 0.0, 1_700_000_000).unwrap();
        let err = ReadingService::step_page(&zero_total, 1, 1_700_000_040);
        assert!(matches!(err, Err(CoreError::InvalidProgress(_))));
    }

    #[test]
    fn estimate_minutes_left_rounds_up_and_handles_zeros() {
        assert_eq!(ReadingService::estimate_minutes_left(0, 45), Some(0));
        assert_eq!(ReadingService::estimate_minutes_left(5, 0), Some(0));
        assert_eq!(ReadingService::estimate_minutes_left(1, 20), Some(1));
        assert_eq!(ReadingService::estimate_minutes_left(2, 35), Some(2));
    }
}
