use crate::setting;
use adw::prelude::*;
use adw::{ApplicationWindow, HeaderBar};
use gtk4::{Button, CssProvider, Image, Label, Orientation, Popover, SearchEntry, Stack, Widget};
use std::cell::RefCell;
use std::rc::Rc;

pub fn create_header_bar(
    window: &ApplicationWindow,
    dynamic_provider: &CssProvider,
    appearance_state: Rc<RefCell<setting::AppearanceSettings>>,
    sidebar: &Widget,
    views_stack: &Stack,
    sidebar_container: &gtk4::Box,
    refresh_reader_cell: Rc<RefCell<Option<Rc<dyn Fn()>>>>,
    toggle_reader_sidebar_cell: Rc<RefCell<Option<Rc<dyn Fn()>>>>,
    search_query: Rc<RefCell<String>>,
    refresh_search_cell: Rc<RefCell<Option<Rc<dyn Fn()>>>>,
    initial_display_name: &str,
) -> (HeaderBar, Label, Button) {
    let header_bar = HeaderBar::new();

    let toggle_sidebar_btn = Button::builder()
        .icon_name("sidebar-show-symbolic")
        .tooltip_text("Боковая панель")
        .build();

    let sidebar_ref = sidebar.clone();
    let stack_for_sidebar = views_stack.clone();
    let toggle_reader_ref = toggle_reader_sidebar_cell.clone();
    toggle_sidebar_btn.connect_clicked(move |_| {
        if stack_for_sidebar.visible_child_name().as_deref() == Some("reader") {
            if let Some(toggle_fn) = toggle_reader_ref.borrow().as_ref() {
                toggle_fn();
            }
        } else {
            sidebar_ref.set_visible(!sidebar_ref.is_visible());
        }
    });
    header_bar.pack_start(&toggle_sidebar_btn);

    let account_box = gtk4::Box::new(Orientation::Horizontal, 6);
    let account_icon = Image::from_icon_name("avatar-default-symbolic");
    let account_label = Label::new(Some(initial_display_name));
    account_label.add_css_class("caption");
    account_box.append(&account_icon);
    account_box.append(&account_label);

    let account_btn = Button::builder()
        .tooltip_text("Аккаунт")
        .css_classes(vec!["flat".to_string()])
        .child(&account_box)
        .build();

    let stack_ref = views_stack.clone();
    let sidebar_box_ref = sidebar_container.clone();
    account_btn.connect_clicked(move |_| {
        sidebar_box_ref.set_visible(false);
        stack_ref.set_visible_child_name("auth");
    });
    header_bar.set_title_widget(Some(&account_btn));

    let search_btn = Button::builder()
        .icon_name("system-search-symbolic")
        .tooltip_text("Поиск")
        .build();

    let search_entry = SearchEntry::builder()
        .placeholder_text("Поиск по названию...")
        .width_chars(25)
        .build();

    let search_popover = Popover::builder()
        .child(&search_entry)
        .autohide(true)
        .build();
    search_popover.set_parent(&search_btn);

    let popover_for_btn = search_popover.clone();
    let entry_for_btn = search_entry.clone();
    search_btn.connect_clicked(move |_| {
        if popover_for_btn.is_visible() {
            popover_for_btn.popdown();
        } else {
            popover_for_btn.popup();
            entry_for_btn.grab_focus();
        }
    });

    let q_ref = search_query.clone();
    let stack_for_search = views_stack.clone();
    let refresh_search_fn = refresh_search_cell.clone();
    let sidebar_for_search = sidebar_container.clone();

    search_entry.connect_search_changed(move |entry| {
        let text = entry.text();
        *q_ref.borrow_mut() = text.to_string();

        if text.is_empty() {
            stack_for_search.set_visible_child_name("library");
        } else {
            sidebar_for_search.set_visible(true);
            if let Some(refresh_fn) = refresh_search_fn.borrow().as_ref() {
                refresh_fn();
            }
            stack_for_search.set_visible_child_name("search_results");
        }
    });

    let q_ref_clear = search_query.clone();
    let stack_for_clear = views_stack.clone();
    let popover_for_stop = search_popover.clone();
    search_entry.connect_stop_search(move |entry| {
        if entry.text().is_empty() {
            popover_for_stop.popdown();
        } else {
            entry.set_text("");
            *q_ref_clear.borrow_mut() = String::new();
            stack_for_clear.set_visible_child_name("library");
        }
    });

    let bookmarks_btn = Button::builder()
        .icon_name("user-bookmarks-symbolic")
        .tooltip_text("Закладки")
        .build();
    let settings_btn = Button::builder()
        .icon_name("emblem-system-symbolic")
        .tooltip_text("Настройки")
        .build();

    let appearance_window = setting::create_appearance_popover(
        &settings_btn.clone().upcast(),
        appearance_state.borrow().clone(),
        {
            crate::apply_global_appearance(window, dynamic_provider, &appearance_state.borrow());
            let win_ref = window.clone();
            let provider_ref = dynamic_provider.clone();
            let state_ref = appearance_state.clone();
            let refresh_reader_ref = refresh_reader_cell.clone();

            move |updated| {
                *state_ref.borrow_mut() = updated.clone();
                setting::save_appearance_settings(&updated);
                crate::apply_global_appearance(&win_ref, &provider_ref, &updated);
                if let Some(cb) = refresh_reader_ref.borrow().as_ref() {
                    cb();
                }
            }
        },
    );
    appearance_window.set_transient_for(Some(window));

    let window_for_toggle = appearance_window.clone();
    settings_btn.connect_clicked(move |_| {
        if window_for_toggle.is_visible() {
            window_for_toggle.set_visible(false);
        } else {
            window_for_toggle.set_visible(true);
            window_for_toggle.present();
        }
    });

    header_bar.pack_end(&settings_btn);
    header_bar.pack_end(&bookmarks_btn);
    header_bar.pack_end(&search_btn);

    (header_bar, account_label, bookmarks_btn)
}
