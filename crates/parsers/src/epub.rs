use std::fs;
use std::path::Path;
use ebook_core::{BookFormat, CoreError, CoreResult};
use roxmltree::Document;
use crate::{BookParser, ParsedBook, ParsedChapter};

pub struct EpubParser;

impl EpubParser {
    pub fn new() -> Self {
        Self
    }

    /// Находим путь к OPF файлу через META-INF/container.xml
    fn get_opf_path(archive: &mut zip::ZipArchive<fs::File>) -> CoreResult<String> {
        let mut container_file = archive.by_name("META-INF/container.xml").map_err(|e| {
            CoreError::ParseError(format!("не найден META-INF/container.xml в epub архиве: {e}"))
        })?;

        let mut xml_content = String::new();
        std::io::Read::read_to_string(&mut container_file, &mut xml_content).map_err(|e| {
            CoreError::ParseError(format!("не удалось прочитать container.xml: {e}"))
        })?;

        let doc = Document::parse(&xml_content).map_err(|e| {
            CoreError::ParseError(format!("ошибка парсинга XML в container.xml: {e}"))
        })?;

        let rootfile_node = doc.descendants().find(|n| n.has_tag_name("rootfile")).ok_or_else(|| {
            CoreError::ParseError("в container.xml не найден тег rootfile".into())
        })?;

        let opf_path = rootfile_node.attribute("full-path").ok_or_else(|| {
            CoreError::ParseError("у тега rootfile в container.xml отсутствует атрибут full-path".into())
        })?;

        Ok(opf_path.to_string())
    }

    /// Парсим OPF файл (metadata, manifest, spine) и извлекаем обложку
    fn parse_opf(
        archive: &mut zip::ZipArchive<fs::File>,
        opf_path: &str,
    ) -> CoreResult<(String, String, Option<Vec<u8>>, Vec<String>, std::collections::HashMap<String, String>)> {
        let opf_content = { // TODO: Возможно, тут все-таки нужен mut но я не могу никак проверить
            let mut opf_file = archive.by_name(opf_path).map_err(|e| {
                CoreError::ParseError(format!("не удалось найти OPF файл '{}' в архиве: {e}", opf_path))
            })?;

            let mut content = String::new();
            std::io::Read::read_to_string(&mut opf_file, &mut content).map_err(|e| {
                CoreError::ParseError(format!("не удалось прочитать OPF файл: {e}"))
            })?;
            content
        }; // Здесь opf_file выходит из области видимости и сбрасывает заём архива (`drop` не нужен)

        let doc = Document::parse(&opf_content).map_err(|e| {
            CoreError::ParseError(format!("ошибка парсинга XML в OPF файле: {e}"))
        })?;

        let opf_dir = Path::new(opf_path).parent().unwrap_or_else(|| Path::new(""));

        let mut title = "Без названия".to_string();
        let mut author = "Неизвестный автор".to_string();
        let mut cover_item_id = None;

        if let Some(metadata_node) = doc.descendants().find(|n| n.has_tag_name("metadata")) {
            for child in metadata_node.children() {
                if child.has_tag_name("title") {
                    if let Some(txt) = child.text() {
                        let trimmed = txt.trim();
                        if !trimmed.is_empty() {
                            title = trimmed.to_string();
                        }
                    }
                } else if child.has_tag_name("creator") {
                    if let Some(txt) = child.text() {
                        let trimmed = txt.trim();
                        if !trimmed.is_empty() {
                            author = trimmed.to_string();
                        }
                    }
                } else if child.has_tag_name("meta") {
                    if child.attribute("name") == Some("cover") {
                        if let Some(content) = child.attribute("content") {
                            cover_item_id = Some(content.to_string());
                        }
                    }
                }
            }
        }

        let mut manifest_map = std::collections::HashMap::new();
        let mut cover_href = None;

        if let Some(manifest_node) = doc.descendants().find(|n| n.has_tag_name("manifest")) {
            for item in manifest_node.children().filter(|n| n.has_tag_name("item")) {
                if let (Some(id), Some(href)) = (item.attribute("id"), item.attribute("href")) {
                    let full_path = opf_dir.join(href);
                    let path_str = full_path.to_string_lossy().replace('\\', "/");
                    manifest_map.insert(id.to_string(), path_str.clone());

                    if let Some(props) = item.attribute("properties") {
                        if props.split_whitespace().any(|p| p == "cover-image") {
                            cover_href = Some(path_str.clone());
                        }
                    }

                    if let Some(ref cov_id) = cover_item_id {
                        if id == cov_id {
                            cover_href = Some(path_str);
                        }
                    }
                }
            }
        }

        let mut spine_ids = Vec::new();
        if let Some(spine_node) = doc.descendants().find(|n| n.has_tag_name("spine")) {
            for itemref in spine_node.children().filter(|n| n.has_tag_name("itemref")) {
                if let Some(idref) = itemref.attribute("idref") {
                    spine_ids.push(idref.to_string());
                }
            }
        }

        let mut cover_bytes = None;
        if let Some(ref cov_path) = cover_href {
            if let Ok(mut img_file) = archive.by_name(cov_path) {
                let mut bytes = Vec::new();
                if std::io::Read::read_to_end(&mut img_file, &mut bytes).is_ok() {
                    cover_bytes = Some(bytes);
                    println!("[EPUB Cover] Успешно извлечена обложка: {}", cov_path);
                }
            }
        }

        Ok((title, author, cover_bytes, spine_ids, manifest_map))
    }

    /// Простейшая очистка XHTML/HTML от тегов для получения чистого текста
fn clean_html_tags(html: &str) -> String {
    let mut result = String::new();
    let mut in_tag = false;
    let mut in_style_or_script = false;
    let mut tag_name = String::new();
    let chars: Vec<char> = html.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];

        if c == '<' {
            in_tag = true;
            tag_name.clear();
            i += 1;
            continue;
        }

        if c == '>' {
            in_tag = false;
            if tag_name == "/style" || tag_name == "/script" {
                in_style_or_script = false;
            }
            tag_name.clear();
            i += 1;
            continue;
        }

        if in_tag {
            if !c.is_whitespace() && tag_name.len() < 16 {
                tag_name.push(c.to_ascii_lowercase());
                if tag_name == "style" || tag_name == "script" {
                    in_style_or_script = true;
                }
            }
            i += 1;
            continue;
        }

        if in_style_or_script {
            i += 1;
            continue;
        }

        if c == '&' {
            let rest: String = chars[i..].iter().take(10).collect();
            if rest.starts_with("&nbsp;") {
                result.push(' ');
                i += 6;
                continue;
            } else if rest.starts_with("&amp;") {
                result.push('&');
                i += 5;
                continue;
            } else if rest.starts_with("&lt;") {
                result.push('<');
                i += 4;
                continue;
            } else if rest.starts_with("&gt;") {
                result.push('>');
                i += 4;
                continue;
            } else if rest.starts_with("&quot;") {
                result.push('"');
                i += 6;
                continue;
            } else if rest.starts_with("&apos;") {
                result.push('\'');
                i += 6;
                continue;
            }
        }

        result.push(c);
        i += 1;
    }

    result
}
}

impl Default for EpubParser {
    fn default() -> Self {
        Self::new()
    }
}

impl BookParser for EpubParser {
    fn format(&self) -> BookFormat {
        BookFormat::Epub
    }

    fn can_parse(&self, path: &Path) -> bool {
        path.extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("epub"))
    }

    fn parse(&self, path: &Path) -> CoreResult<ParsedBook> {
        if !self.can_parse(path) {
            return Err(CoreError::ParseError(format!(
                "файл '{}' не имеет расширения .epub",
                path.display()
            )));
        }

        let file = fs::File::open(path).map_err(|e| {
            CoreError::ParseError(format!("не удалось открыть epub как архив: {e}"))
        })?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| {
            CoreError::ParseError(format!("ошибка чтения структуры zip в epub: {e}"))
        })?;

        let opf_path = Self::get_opf_path(&mut archive)?;
        let (title, author, cover, spine_ids, manifest_map) = Self::parse_opf(&mut archive, &opf_path)?;

        let mut chapters = Vec::new();
        for (index, idref) in spine_ids.iter().enumerate() {
            if let Some(file_path) = manifest_map.get(idref) {
                if let Ok(mut chapter_file) = archive.by_name(file_path) {
                    let mut html_content = String::new();
                    if std::io::Read::read_to_string(&mut chapter_file, &mut html_content).is_ok() {
                        let text_content = Self::clean_html_tags(&html_content);
                        
                        if text_content.chars().any(|c| !c.is_whitespace()) {
                            chapters.push(ParsedChapter {
                                index,
                                title: format!("Глава {}", index + 1),
                                href: Some(file_path.clone()),
                                content: text_content,
                            });
                        }
                    }
                }
            }
        }

        if chapters.is_empty() {
            chapters.push(ParsedChapter {
                index: 0,
                title: title.clone(),
                href: None,
                content: String::new(),
            });
        }

        Ok(ParsedBook {
            title,
            author,
            language: None,
            format: BookFormat::Epub,
            chapters,
            cover,
        })
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_html_tags_strips_tags_skips_style_and_script_and_decodes_entities() {
        let html = r#"
            <html>
              <head>
                <style>.hidden { color: red; }</style>
                <script>alert("xss");</script>
              </head>
              <body>
                <p>Текст с пробелами & <tag> "цитата" 'апостроф'</p>
              </body>
            </html>
        "#;

        let cleaned = EpubParser::clean_html_tags(html);
        assert!(!cleaned.contains(".hidden"), "cleaned = {cleaned:?}");
        assert!(!cleaned.contains("alert"), "cleaned = {cleaned:?}");
        assert!(cleaned.contains("Текст\u{a0}с\u{a0}пробелами"), "cleaned = {cleaned:?}");
        assert!(cleaned.contains("& "), "cleaned = {cleaned:?}");
        assert!(cleaned.contains("\"цитата\""), "cleaned = {cleaned:?}");
        assert!(cleaned.contains("'апостроф'"), "cleaned = {cleaned:?}");
    }

    #[test]
    fn parser_format_and_can_parse_check_extension() {
        let parser = EpubParser::new();
        assert_eq!(parser.format(), BookFormat::Epub);
        assert!(parser.can_parse(Path::new("book.epub")));
        assert!(parser.can_parse(Path::new("BOOK.EPUB")));
        assert!(!parser.can_parse(Path::new("book.fb2")));
        assert!(!parser.can_parse(Path::new("book.txt")));
    }
}
