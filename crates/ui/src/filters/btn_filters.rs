use gtk4::prelude::*;
use gtk4::{Box as GtkBox, Orientation, ToggleButton};
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooksViewMode {
    GridAll,        
    CompactPartial, 
}

impl Default for BooksViewMode {
    fn default() -> Self {
        Self::GridAll
    }
}

pub fn create_view_mode_buttons<F>(current_mode: BooksViewMode, on_change: F) -> GtkBox
where
    F: Fn(BooksViewMode) + 'static,
{
    let container = GtkBox::new(Orientation::Horizontal, 4);
    container.set_valign(gtk4::Align::Center);
    container.add_css_class("view-mode-switcher");

    let grid_btn = ToggleButton::builder()
        .icon_name("view-grid-symbolic")
        .tooltip_text("Все книги (сетка)")
        .active(current_mode == BooksViewMode::GridAll)
        .css_classes(vec!["flat".to_string(), "view-mode-btn".to_string()])
        .build();

    let list_btn = ToggleButton::builder()
        .icon_name("view-list-symbolic")
        .tooltip_text("Компактный вид (часть книг)")
        .active(current_mode == BooksViewMode::CompactPartial)
        .css_classes(vec!["flat".to_string(), "view-mode-btn".to_string()])
        .build();

    list_btn.set_group(Some(&grid_btn));

    let on_change = Rc::new(on_change);

    {
        let on_change = on_change.clone();
        grid_btn.connect_toggled(move |btn| {
            if btn.is_active() {
                on_change(BooksViewMode::GridAll);
            }
        });
    }

    {
        let on_change = on_change.clone();
        list_btn.connect_toggled(move |btn| {
            if btn.is_active() {
                on_change(BooksViewMode::CompactPartial);
            }
        });
    }

    container.append(&grid_btn);
    container.append(&list_btn);

    container
}

pub fn apply_view_mode_limit<T>(items: Vec<T>, mode: BooksViewMode, compact_limit: usize) -> (Vec<T>, usize) {
    let total = items.len();
    match mode {
        BooksViewMode::GridAll => (items, total),
        BooksViewMode::CompactPartial => {
            let limited: Vec<T> = items.into_iter().take(compact_limit).collect();
            (limited, total)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_mode_default_is_grid_all() {
        assert_eq!(BooksViewMode::default(), BooksViewMode::GridAll);
    }

    #[test]
    fn apply_view_mode_limit_respects_mode_and_total() {
        let items = vec!["a", "b", "c", "d"];

        let (all_items, all_total) =
            apply_view_mode_limit(items.clone(), BooksViewMode::GridAll, 2);
        assert_eq!(all_items, vec!["a", "b", "c", "d"]);
        assert_eq!(all_total, 4);

        let (compact_items, compact_total) =
            apply_view_mode_limit(items.clone(), BooksViewMode::CompactPartial, 2);
        assert_eq!(compact_items, vec!["a", "b"]);
        assert_eq!(compact_total, 4);

        let (zero_items, zero_total) =
            apply_view_mode_limit(items, BooksViewMode::CompactPartial, 0);
        assert!(zero_items.is_empty());
        assert_eq!(zero_total, 4);
    }
}
