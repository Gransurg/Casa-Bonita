use std::fs;
use std::path::Path;

use ebook_core::{BookFormat, CoreError, CoreResult};

use crate::{BookParser, ParsedBook, ParsedChapter};

pub struct TxtParser;

impl TxtParser {
    pub fn new() -> Self {
        Self
    }

    fn extract_title(path: &Path) -> String {
        path.file_stem()
            .and_then(|s| s.to_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Без названия")
            .to_string()
    }

    fn decode_bytes(bytes: Vec<u8>) -> CoreResult<String> {
        if std::str::from_utf8(&bytes).is_ok() {
            // Безопасно, так как валидность UTF-8 уже проверена выше.
            let text = unsafe { String::from_utf8_unchecked(bytes) };
            return Ok(text);
        }

        let (cow, _, had_errors) = encoding_rs::WINDOWS_1251.decode(&bytes);
        if had_errors {
            return Err(CoreError::ParseError(
                "не удалось декодировать TXT-файл ни в UTF-8, ни в Windows-1251".into(),
            ));
        }

        Ok(cow.into_owned())
    }
}

impl Default for TxtParser {
    fn default() -> Self {
        Self::new()
    }
}

impl BookParser for TxtParser {
    fn format(&self) -> BookFormat {
        BookFormat::Txt
    }

    fn can_parse(&self, path: &Path) -> bool {
        path.extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"))
    }

    fn parse(&self, path: &Path) -> CoreResult<ParsedBook> {
        if !self.can_parse(path) {
            return Err(CoreError::ParseError(format!(
                "файл '{}' не имеет расширения .txt",
                path.display()
            )));
        }

        let bytes = fs::read(path).map_err(|err| {
            CoreError::ParseError(format!(
                "не удалось прочитать TXT-файл '{}': {err}",
                path.display()
            ))
        })?;

        let content = Self::decode_bytes(bytes)?;
        let title = Self::extract_title(path);

        let has_text = content.chars().any(|c| !c.is_whitespace());
        let chapters = if !has_text {
            Vec::new()
        } else {
            vec![ParsedChapter {
                index: 0,
                title: title.clone(),
                href: None,
                content,
            }]
        };
        let cover = {
            let parent_dir = path.parent();
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            
            let mut found_bytes = None;
            
            if let Some(dir) = parent_dir {
                let possible_names = vec![
                    stem.to_string(),
                    "cover".to_string(),
                    "folder".to_string(),
                    "poster".to_string(),
                    "front".to_string(),
                ];

                let extensions = ["jpg", "JPG", "jpeg", "JPEG", "png", "PNG"];

                'outer: for name in possible_names {
                    for ext in &extensions {
                        let candidate = dir.join(format!("{}.{}", name, ext));
                        if candidate.exists() {
                            println!("[TXT Cover] Найдена обложка: {}", candidate.display());
                            if let Ok(bytes) = fs::read(&candidate) {
                                found_bytes = Some(bytes);
                                break 'outer;
                            }
                        }
                    }
                }
            }

            if found_bytes.is_none() {
                println!("[TXT Cover] Обложка не найдена для файла: {}", path.display());
            }

            found_bytes
        };

        Ok(ParsedBook {
            title,
            author: "Неизвестный автор".to_string(),
            language: None,
            format: BookFormat::Txt,
            chapters,
            cover,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn extract_title_trims_stem_and_falls_back_when_empty() {
        assert_eq!(
            TxtParser::extract_title(Path::new("/books/  Война и мир .txt")),
            "Война и мир"
        );
        assert_eq!(
            TxtParser::extract_title(Path::new("/books/   .txt")),
            "Без названия"
        );
        assert_eq!(
            TxtParser::extract_title(&PathBuf::new()),
            "Без названия"
        );
    }

    #[test]
    fn decode_bytes_supports_utf8_and_windows_1251() {
        let utf8_bytes = "Привет, мир!".as_bytes().to_vec();
        assert_eq!(TxtParser::decode_bytes(utf8_bytes).unwrap(), "Привет, мир!");

        let (win1251_cow, _, had_errors) = encoding_rs::WINDOWS_1251.encode("Глава первая");
        assert!(!had_errors);
        let decoded = TxtParser::decode_bytes(win1251_cow.into_owned()).unwrap();
        assert_eq!(decoded, "Глава первая");
    }

    #[test]
    fn parser_format_and_can_parse_check_extension() {
        let parser = TxtParser::new();
        assert_eq!(parser.format(), BookFormat::Txt);
        assert!(parser.can_parse(Path::new("book.txt")));
        assert!(parser.can_parse(Path::new("BOOK.TXT")));
        assert!(!parser.can_parse(Path::new("book.fb2")));
        assert!(!parser.can_parse(Path::new("book")));
    }
}
