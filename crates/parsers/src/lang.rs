use whatlang::{detect, Lang};

const MAX_SAMPLE_CHARS: usize = 3000;
const MIN_CONFIDENCE: f64 = 0.35;

pub fn lang_display_name(lang: Lang) -> &'static str {
    match lang {
        Lang::Rus => "Русский",
        Lang::Eng => "Английский",
        Lang::Fra => "Французский",
        Lang::Deu => "Немецкий",
        Lang::Spa => "Испанский",
        Lang::Ita => "Итальянский",
        Lang::Por => "Португальский",
        Lang::Ukr => "Украинский",
        Lang::Bel => "Белорусский",
        Lang::Pol => "Польский",
        Lang::Ces => "Чешский",
        Lang::Slk => "Словацкий",
        Lang::Bul => "Болгарский",
        Lang::Srp => "Сербский",
        Lang::Hrv => "Хорватский",
        Lang::Nld => "Нидерландский",
        Lang::Swe => "Шведский",
        Lang::Dan => "Датский",
        Lang::Nob => "Норвежский",
        Lang::Fin => "Финский",
        Lang::Est => "Эстонский",
        Lang::Lav => "Латышский",
        Lang::Lit => "Литовский",
        Lang::Ell => "Греческий",
        Lang::Tur => "Турецкий",
        Lang::Ara => "Арабский",
        Lang::Heb => "Иврит",
        Lang::Pes => "Персидский",
        Lang::Hin => "Хинди",
        Lang::Ben => "Бенгальский",
        Lang::Jpn => "Японский",
        Lang::Kor => "Корейский",
        Lang::Cmn => "Китайский",
        Lang::Vie => "Вьетнамский",
        Lang::Tha => "Тайский",
        Lang::Ind => "Индонезийский",
        Lang::Kat => "Грузинский",
        Lang::Hye => "Армянский",
        Lang::Ron => "Румынский",
        Lang::Hun => "Венгерский",
        Lang::Cat => "Каталанский",
        Lang::Epo => "Эсперанто",
        Lang::Lat => "Латинский",
        _ => "Неизвестный язык",
    }
}

pub fn detect_book_language(book: &crate::ParsedBook) -> Option<&'static str> {
    let mut sample = String::new();
    let mut char_count = 0usize;

    'outer: for chapter in &book.chapters {
        for line in chapter.content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            for ch in trimmed.chars() {
                sample.push(ch);
                char_count += 1;
                if char_count >= MAX_SAMPLE_CHARS {
                    break 'outer;
                }
            }
            sample.push('\n');
            char_count += 1;
            if char_count >= MAX_SAMPLE_CHARS {
                break 'outer;
            }
        }
    }

    let trimmed_sample = sample.trim();
    if trimmed_sample.is_empty() {
        return None;
    }

    let info = detect(trimmed_sample)?;
    if info.is_reliable() || info.confidence() >= MIN_CONFIDENCE {
        Some(lang_display_name(info.lang()))
    } else {
        None
    }
}
