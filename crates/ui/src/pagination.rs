pub const PARAGRAPHS_PER_PAGE: usize = 40;
const WORDS_PER_MINUTE: usize = 190;

pub fn paginate_chapter_content(content: &str) -> Vec<Vec<String>> {
    let paragraphs: Vec<String> = content
        .split('\n')
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();

    if paragraphs.is_empty() {
        return vec![Vec::new()];
    }

    paragraphs
        .chunks(PARAGRAPHS_PER_PAGE)
        .map(|chunk| chunk.to_vec())
        .collect()
}

pub fn estimate_remaining_minutes(pages: &[Vec<String>], current_page_idx: usize) -> usize {
    if current_page_idx >= pages.len() {
        return 0;
    }

    let remaining_words: usize = pages[current_page_idx..]
        .iter()
        .flat_map(|page| page.iter())
        .map(|para| para.split_whitespace().count())
        .sum();

    if remaining_words == 0 {
        return 0;
    }

    remaining_words.div_ceil(WORDS_PER_MINUTE).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paginate_empty_or_whitespace_returns_single_empty_page() {
        assert_eq!(paginate_chapter_content(""), vec![Vec::<String>::new()]);
        assert_eq!(paginate_chapter_content("   \n\t\n  "), vec![Vec::<String>::new()]);
    }

    #[test]
    fn paginate_trims_paragraphs_skips_blank_lines_and_chunks_by_limit() {
        let total_lines = PARAGRAPHS_PER_PAGE + 7;
        let input = (0..total_lines)
            .map(|i| {
                if i % 5 == 0 {
                    format!("   \n  Абзац {i}  \n   ")
                } else {
                    format!("  Абзац {i}  ")
                }
            })
            .collect::<Vec<_>>()
            .join("\n");

        let pages = paginate_chapter_content(&input);
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].len(), PARAGRAPHS_PER_PAGE);
        assert_eq!(pages[1].len(), 7);
        assert_eq!(pages[0][0], "Абзац 0");
        assert_eq!(pages[1][6], format!("Абзац {}", total_lines - 1));
    }

    #[test]
    fn estimate_remaining_minutes_handles_edge_cases_and_rounds_up() {
        let pages = vec![
            vec!["слово ".repeat(WORDS_PER_MINUTE)],
            vec!["слово ".repeat(5)],
        ];

        assert_eq!(estimate_remaining_minutes(&pages, 0), 2);
        assert_eq!(estimate_remaining_minutes(&pages, 1), 1);
        assert_eq!(estimate_remaining_minutes(&pages, 2), 0);

        let empty_word_pages = vec![vec!["   ".to_string(), "\t\n".to_string()]];
        assert_eq!(estimate_remaining_minutes(&empty_word_pages, 0), 0);
    }
}
