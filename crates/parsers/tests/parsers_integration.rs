use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use base64::Engine;
use ebook_core::{BookFormat, CoreError};
use ebook_parsers::{BookParser, EpubParser, Fb2Parser, TxtParser};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("casa_bonita_{prefix}_{pid}_{id}"));
        fs::create_dir_all(&path).expect("failed to create temp test dir");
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

// Минимальный валидный 1 на 1 PNG в байтах
const TINY_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
    0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90,
    0x77, 0x53, 0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8,
    0xCF, 0xC0, 0x00, 0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D, 0xB0, 0x00, 0x00, 0x00,
    0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

#[test]
fn txt_parser_reads_utf8_win1251_and_finds_cover() {
    let dir = TempDirGuard::new("txt");
    let parser = TxtParser::new();
    assert_eq!(parser.format(), BookFormat::Txt);

    // UTF-8 файл + обложка с именем <stem>.png
    let utf8_path = dir.path().join("Космическая одиссея.txt");
    fs::write(&utf8_path, "Первая строка\nВторая строка").expect("write utf8 txt");
    let cover_path = dir.path().join("Космическая одиссея.png");
    fs::write(&cover_path, TINY_PNG).expect("write cover png");

    let book = parser.parse(&utf8_path).expect("parse utf8 txt");
    assert_eq!(book.title, "Космическая одиссея");
    assert_eq!(book.author, "Неизвестный автор");
    assert_eq!(book.format, BookFormat::Txt);
    assert_eq!(book.chapters.len(), 1);
    assert!(book.chapters[0].content.contains("Первая строка"));
    assert!(book.chapters[0].content.contains("Вторая строка"));
    assert_eq!(book.cover.as_deref(), Some(TINY_PNG));

    // Windows-1251 файл без обложки
    let cp1251_path = dir.path().join("win_book.txt");
    let (encoded, _, had_errors) = encoding_rs::WINDOWS_1251.encode("Привет из Windows-1251");
    assert!(!had_errors);
    fs::write(&cp1251_path, encoded.as_ref()).expect("write cp1251 txt");

    let cp_book = parser.parse(&cp1251_path).expect("parse cp1251 txt");
    assert_eq!(cp_book.title, "win_book");
    assert_eq!(cp_book.chapters[0].content, "Привет из Windows-1251");
    assert!(cp_book.cover.is_none());

    // Пустой файл даёт пустой список глав
    let empty_path = dir.path().join("empty.txt");
    fs::write(&empty_path, "   \n\t  ").expect("write empty txt");
    let empty_book = parser.parse(&empty_path).expect("parse empty txt");
    assert!(empty_book.chapters.is_empty());

    // Неподдерживаемое расширение возвращает ParseError
    let wrong_ext = dir.path().join("not_txt.md");
    fs::write(&wrong_ext, "hello").expect("write md");
    assert!(matches!(
        parser.parse(&wrong_ext),
        Err(CoreError::ParseError(_))
    ));
}

#[test]
fn fb2_parser_extracts_metadata_chapters_notes_and_cover() {
    let dir = TempDirGuard::new("fb2");
    let fb2_path = dir.path().join("sample.fb2");
    let b64_cover = base64::engine::general_purpose::STANDARD.encode(TINY_PNG);

    let xml = format!(
        r##"<?xml version="1.0" encoding="utf-8"?>
<FictionBook xmlns="http://www.gribuser.ru/xml/fictionbook/2.0" xmlns:l="http://www.w3.org/1999/xlink">
  <description>
    <title-info>
      <book-title>  Звёздные дневники  </book-title>
      <author>
        <first-name>Ийон</first-name>
        <last-name>Тихий</last-name>
      </author>
      <coverpage><image l:href="#cover.png"/></coverpage>
    </title-info>
  </description>
  <body>
    <section>
      <title><p>Путешествие первое</p></title>
      <p>Абзац один.</p>
      <p>Абзац два.</p>
    </section>
    <section>
      <p>Глава без заголовка.</p>
    </section>
  </body>
  <body name="notes">
    <section>
      <title><p>1</p></title>
      <p>Текст примечания один.</p>
    </section>
  </body>
  <binary id="cover.png" content-type="image/png">{b64_cover}</binary>
</FictionBook>"##
    );

    fs::write(&fb2_path, xml).expect("write fb2");

    let parser = Fb2Parser::new();
    assert_eq!(parser.format(), BookFormat::Fb2);

    let book = parser.parse(&fb2_path).expect("parse fb2");
    assert_eq!(book.title, "Звёздные дневники");
    assert_eq!(book.author, "Ийон Тихий");
    assert_eq!(book.format, BookFormat::Fb2);
    assert_eq!(book.cover.as_deref(), Some(TINY_PNG));

    // Ожидаем 2 обычные главы + 1 агрегированную главу "Примечания"
    assert_eq!(book.chapters.len(), 3);
    assert_eq!(book.chapters[0].title, "Путешествие первое");
    assert!(book.chapters[0].content.contains("Абзац один."));
    assert_eq!(book.chapters[1].title, "Глава 2");
    assert!(book.chapters[1].content.contains("Глава без заголовка."));
    assert_eq!(book.chapters[2].title, "Примечания");
    assert!(book.chapters[2].content.contains("[1]"));
    assert!(book.chapters[2].content.contains("Текст примечания один."));
}

#[test]
fn epub_parser_reads_archive_cleans_html_and_extracts_cover() {
    let dir = TempDirGuard::new("epub");
    let epub_path = dir.path().join("test_book.epub");

    let container_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>"#;

    let opf_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:title>Путь к звёздам</dc:title>
    <dc:creator>Экипаж</dc:creator>
    <meta name="cover" content="cover-img"/>
  </metadata>
  <manifest>
    <item id="cover-img" href="images/cover.png" media-type="image/png"/>
    <item id="ch1" href="text/ch1.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine>
    <itemref idref="ch1"/>
  </spine>
</package>"#;

    let ch1_xhtml = r#"<?xml version="1.0" encoding="UTF-8"?>
<html>
  <head>
    <title>Глава 1</title>
  </head>
  <body>
    <p>Привет &amp; &quot;мир&quot;&nbsp;!</p>
  </body>
</html>"#;

    let file = fs::File::create(&epub_path).expect("create epub file");
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default();

    zip.start_file("META-INF/container.xml", options).expect("zip container");
    zip.write_all(container_xml.as_bytes()).expect("write container");

    zip.start_file("OEBPS/content.opf", options).expect("zip opf");
    zip.write_all(opf_xml.as_bytes()).expect("write opf");

    zip.start_file("OEBPS/images/cover.png", options).expect("zip cover");
    zip.write_all(TINY_PNG).expect("write cover");

    zip.start_file("OEBPS/text/ch1.xhtml", options).expect("zip ch1");
    zip.write_all(ch1_xhtml.as_bytes()).expect("write ch1");

    zip.finish().expect("finish epub zip");

    let parser = EpubParser::new();
    assert_eq!(parser.format(), BookFormat::Epub);

    let book = parser.parse(&epub_path).expect("parse epub");
    assert_eq!(book.title, "Путь к звёздам");
    assert_eq!(book.author, "Экипаж");
    assert_eq!(book.format, BookFormat::Epub);
    assert_eq!(book.cover.as_deref(), Some(TINY_PNG));
    assert_eq!(book.chapters.len(), 1);
    assert!(
        book.chapters[0].content.contains("Привет")
            && book.chapters[0].content.contains("&")
            && book.chapters[0].content.contains("\"мир\""),
        "unexpected cleaned content: {:?}",
        book.chapters[0].content
    );
}

#[test]
fn parsers_return_parse_error_on_missing_or_corrupted_files() {
    let dir = TempDirGuard::new("errors");
    let missing = dir.path().join("does_not_exist.fb2");
    assert!(matches!(
        Fb2Parser::new().parse(&missing),
        Err(CoreError::ParseError(_))
    ));

    let broken_zip = dir.path().join("broken.epub");
    fs::write(&broken_zip, "not a zip archive").expect("write broken epub");
    assert!(matches!(
        EpubParser::new().parse(&broken_zip),
        Err(CoreError::ParseError(_))
    ));

    let broken_xml = dir.path().join("broken.fb2");
    fs::write(&broken_xml, "<FictionBook><unclosed>").expect("write broken fb2");
    assert!(matches!(
        Fb2Parser::new().parse(&broken_xml),
        Err(CoreError::ParseError(_))
    ));
}
