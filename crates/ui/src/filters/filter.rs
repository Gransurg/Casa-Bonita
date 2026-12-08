use ebook_parsers::ParsedBook;
use gtk4::{DropDown, StringList};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortMode {
    RecentRead,
    AddedDesc,
    AddedAsc,
    TitleAsc,
    TitleDesc,
}

impl SortMode {
    pub const ALL: [Self; 4] = [
        Self::AddedDesc,
        Self::AddedAsc,
        Self::TitleAsc,
        Self::TitleDesc,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::RecentRead => "По времени открытия",
            Self::AddedDesc => "По дате добавления",
            Self::AddedAsc => "Сначала старые",
            Self::TitleAsc => "По названию (А–Я)",
            Self::TitleDesc => "По названию (Я–А)",
        }
    }

    pub fn from_index(idx: u32) -> Self {
        Self::ALL.get(idx as usize).copied().unwrap_or(Self::AddedDesc)
    }

    pub fn to_index(self) -> u32 {
        Self::ALL
            .iter()
            .position(|&m| m == self)
            .unwrap_or(0) as u32
    }
}

pub fn sort_books_with_timestamps(
    books: &[(i64, bool, ParsedBook)],
    mode: SortMode,
    added_timestamps: &HashMap<i64, i64>,
) -> Vec<(usize, i64, bool, ParsedBook)> {
    let mut items: Vec<(usize, i64, bool, ParsedBook)> = books
        .iter()
        .enumerate()
        .map(|(orig_idx, (id, is_fav, book))| (orig_idx, *id, *is_fav, book.clone()))
        .collect();

    match mode {
        SortMode::RecentRead => {
        }
        SortMode::AddedDesc => {
            items.sort_by(|a, b| {
                let ts_a = added_timestamps.get(&a.1).copied().unwrap_or(a.1);
                let ts_b = added_timestamps.get(&b.1).copied().unwrap_or(b.1);
                ts_b.cmp(&ts_a)
                    .then_with(|| b.1.cmp(&a.1))
                    .then_with(|| b.0.cmp(&a.0))
            });
        }
        SortMode::AddedAsc => {
            items.sort_by(|a, b| {
                let ts_a = added_timestamps.get(&a.1).copied().unwrap_or(a.1);
                let ts_b = added_timestamps.get(&b.1).copied().unwrap_or(b.1);
                ts_a.cmp(&ts_b)
                    .then_with(|| a.1.cmp(&b.1))
                    .then_with(|| a.0.cmp(&b.0))
            });
        }
        SortMode::TitleAsc => {
            items.sort_by(|a, b| {
                a.3.title
                    .to_lowercase()
                    .cmp(&b.3.title.to_lowercase())
                    .then_with(|| a.3.title.cmp(&b.3.title))
                    .then_with(|| a.1.cmp(&b.1))
            });
        }
        SortMode::TitleDesc => {
            items.sort_by(|a, b| {
                b.3.title
                    .to_lowercase()
                    .cmp(&a.3.title.to_lowercase())
                    .then_with(|| b.3.title.cmp(&a.3.title))
                    .then_with(|| b.1.cmp(&a.1))
            });
        }
    }

    items
}

pub fn create_sort_filter_dropdown<F>(current_mode: SortMode, on_change: F) -> DropDown
where
    F: Fn(SortMode) + 'static,
{
    let labels: Vec<&str> = SortMode::ALL.iter().map(|m| m.label()).collect();
    let string_list = StringList::new(&labels);

    let selected_idx = if SortMode::ALL.contains(&current_mode) {
        current_mode.to_index()
    } else {
        SortMode::AddedDesc.to_index()
    };

    let dropdown = DropDown::builder()
        .model(&string_list)
        .selected(selected_idx)
        .valign(gtk4::Align::Center)
        .css_classes(vec!["sort-filter-dropdown".to_string()])
        .build();

    let on_change = Rc::new(on_change);
    dropdown.connect_selected_notify(move |dd| {
        let mode = SortMode::from_index(dd.selected());
        on_change(mode);
    });

    dropdown
}
