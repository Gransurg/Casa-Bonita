pub mod card;
pub mod header_bookmarks;

use adw::prelude::*;
use ebook_db::{AnnotationRecord, AnnotationRepository};
use gtk4::{
    gdk, gio, Box, Button, GestureClick, Label, Orientation, PolicyType, PopoverMenu,
    ScrolledWindow, TextView, Widget, WrapMode,
};
use rusqlite::Connection;
use std::cell::RefCell;
use std::rc::Rc;
pub use header_bookmarks::create_header_bookmarks_popover;

use card::build_note_card;

pub struct NotesTab {
    pub widget: Widget,
    refresh_fn: Rc<dyn Fn()>,
}

impl NotesTab {
    pub fn new(
        book_id: i64,
        chapter_titles: Rc<Vec<String>>,
        db_conn: Rc<RefCell<Connection>>,
        on_jump_to_note: Rc<dyn Fn(usize, usize, Option<String>)>,
        on_count_changed: Rc<dyn Fn(usize)>,
    ) -> Self {
        let scroll = ScrolledWindow::builder()
            .hscrollbar_policy(PolicyType::Never)
            .vexpand(true)
            .build();

        let container = Box::new(Orientation::Vertical, 10);
        container.set_margin_start(12);
        container.set_margin_end(12);
        container.set_margin_top(12);
        container.set_margin_bottom(12);

        let header_row = Box::new(Orientation::Horizontal, 6);
        let section_lbl = Label::builder()
            .label("ЗАМЕТКИ")
            .halign(gtk4::Align::Start)
            .hexpand(true)
            .css_classes(vec!["caption-heading".to_string(), "dim-label".to_string()])
            .build();
        header_row.append(&section_lbl);
        container.append(&header_row);

        let list_box = Box::new(Orientation::Vertical, 10);
        container.append(&list_box);

        scroll.set_child(Some(&container));

        let refresh_slot: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));

        let refresh_fn: Rc<dyn Fn()> = {
            let list_ref = list_box.clone();
            let db_ref = db_conn.clone();
            let titles_ref = chapter_titles.clone();
            let jump_cb = on_jump_to_note.clone();
            let count_cb = on_count_changed.clone();
            let slot_ref = refresh_slot.clone();

            Rc::new(move || {
                while let Some(child) = list_ref.first_child() {
                    list_ref.remove(&child);
                }

                let records: Vec<AnnotationRecord> = {
                    let conn = db_ref.borrow();
                    AnnotationRepository::get_notes_by_book(&conn, book_id).unwrap_or_default()
                };

                count_cb(records.len());

                if records.is_empty() {
                    let empty_lbl = Label::builder()
                        .label("Выделите текст на странице и нажмите ПКМ, чтобы добавить заметку")
                        .wrap(true)
                        .halign(gtk4::Align::Start)
                        .css_classes(vec!["dim-label".to_string(), "caption".to_string()])
                        .build();
                    list_ref.append(&empty_lbl);
                    return;
                }

                for record in records {
                    let chapter_title = titles_ref
                        .get(record.chapter_index)
                        .cloned()
                        .unwrap_or_else(|| format!("Глава {}", record.chapter_index + 1));

                    let note_id = record.id;
                    let target_chapter = record.chapter_index;
                    let target_page = record.page_index;

                    let jump_target_text = record
                        .text_content
                        .clone()
                        .filter(|s| !s.trim().is_empty())
                        .or_else(|| {
                            record
                                .note_content
                                .clone()
                                .filter(|s| !s.trim().is_empty())
                        });

                    let jump_inner = jump_cb.clone();
                    let db_del = db_ref.clone();
                    let slot_del = slot_ref.clone();

                    let card_widget = build_note_card(
                        &record,
                        &chapter_title,
                        Rc::new(move || {
                            jump_inner(target_chapter, target_page, jump_target_text.clone());
                        }),
                        Rc::new(move || {
                            {
                                let conn = db_del.borrow();
                                let _ = AnnotationRepository::delete_by_id(&conn, note_id);
                            }
                            if let Some(refresh_again) = slot_del.borrow().as_ref() {
                                refresh_again();
                            }
                        }),
                    );

                    list_ref.append(&card_widget);
                }
            })
        };

        *refresh_slot.borrow_mut() = Some(refresh_fn.clone());
        refresh_fn();

        Self {
            widget: scroll.upcast(),
            refresh_fn,
        }
    }

    pub fn refresh(&self) {
        (self.refresh_fn)();
    }
}

pub fn attach_page_note_context_menu(
    paragraphs_box: &Box,
    book_id: i64,
    chapter_index: usize,
    page_index: usize,
    db_conn: Rc<RefCell<Connection>>,
    on_note_saved: Rc<dyn Fn()>,
) {
    let menu_model = gio::Menu::new();
    menu_model.append(Some("Добавить заметку"), Some("reader.add-note"));

    let popover = PopoverMenu::from_model(Some(&menu_model));
    popover.set_parent(paragraphs_box);
    popover.set_has_arrow(true);

    let active_label: Rc<RefCell<Option<Label>>> = Rc::new(RefCell::new(None));

    let action_group = gio::SimpleActionGroup::new();
    let add_note_action = gio::SimpleAction::new("add-note", None);

    let active_for_action = active_label.clone();
    let db_for_action = db_conn.clone();
    let saved_cb = on_note_saved.clone();

    add_note_action.connect_activate(move |_, _| {
        let lbl_opt = active_for_action.borrow().clone();
        let Some(lbl) = lbl_opt else { return };

        let selected_text = extract_selected_text(&lbl);
        if selected_text.is_empty() {
            return;
        }

        let parent_window = lbl
            .root()
            .and_then(|r| r.downcast::<gtk4::Window>().ok());

        open_note_editor_window(
            parent_window,
            selected_text,
            book_id,
            chapter_index,
            page_index,
            db_for_action.clone(),
            saved_cb.clone(),
        );
    });

    action_group.add_action(&add_note_action);
    paragraphs_box.insert_action_group("reader", Some(&action_group));

    let right_click = GestureClick::new();
    right_click.set_button(3);
    right_click.set_propagation_phase(gtk4::PropagationPhase::Capture);

    let box_for_click = paragraphs_box.clone();
    let popover_for_click = popover.clone();
    let action_for_click = add_note_action.clone();
    let active_for_click = active_label.clone();

    right_click.connect_pressed(move |gesture, _, x, y| {
        if box_for_click.root().is_none() || popover_for_click.native().is_none() {
            return;
        }

        let hit_label = box_for_click
            .pick(x, y, gtk4::PickFlags::DEFAULT)
            .and_then(|w| w.downcast::<Label>().ok());

        let has_selection = hit_label
            .as_ref()
            .map(|lbl| !extract_selected_text(lbl).is_empty())
            .unwrap_or(false);

        *active_for_click.borrow_mut() = hit_label;
        action_for_click.set_enabled(has_selection);

        if has_selection {
            let rect = gdk::Rectangle::new(x as i32, y as i32, 1, 1);
            popover_for_click.set_pointing_to(Some(&rect));
            popover_for_click.popup();
            gesture.set_state(gtk4::EventSequenceState::Claimed);
        }
    });

    paragraphs_box.add_controller(right_click);

    let popover_for_destroy = popover.clone();
    paragraphs_box.connect_destroy(move |_| {
        popover_for_destroy.popdown();
        popover_for_destroy.unparent();
    });
}

fn extract_selected_text(label: &Label) -> String {
    if let Some((start, end)) = label.selection_bounds() {
        let full = label.text();
        let s = start.max(0) as usize;
        let e = end.max(0) as usize;
        let (from, to) = if s <= e { (s, e) } else { (e, s) };

        full.chars()
            .skip(from)
            .take(to.saturating_sub(from))
            .collect::<String>()
            .trim()
            .to_string()
    } else {
        String::new()
    }
}

fn open_note_editor_window(
    parent: Option<gtk4::Window>,
    selected_quote: String,
    book_id: i64,
    chapter_index: usize,
    page_index: usize,
    db_conn: Rc<RefCell<Connection>>,
    on_note_saved: Rc<dyn Fn()>,
) {
    let dialog = adw::Window::builder()
        .title("Новая заметка")
        .modal(true)
        .default_width(380)
        .default_height(280)
        .resizable(false)
        .build();

    if let Some(ref win) = parent {
        dialog.set_transient_for(Some(win));
    }

    let root = Box::new(Orientation::Vertical, 12);
    root.set_margin_start(18);
    root.set_margin_end(18);
    root.set_margin_top(16);
    root.set_margin_bottom(16);

    let title_lbl = Label::builder()
        .label("Новая заметка")
        .halign(gtk4::Align::Start)
        .css_classes(vec!["title-4".to_string()])
        .build();
    root.append(&title_lbl);

    let quote_preview = Label::builder()
        .label(&format!("«{}»", selected_quote))
        .wrap(true)
        .max_width_chars(42)
        .lines(3)
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .halign(gtk4::Align::Start)
        .css_classes(vec!["caption".to_string(), "dim-label".to_string()])
        .build();
    root.append(&quote_preview);

    let note_scroll = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vexpand(true)
        .min_content_height(100)
        .build();

    let text_view = TextView::builder()
        .wrap_mode(WrapMode::WordChar)
        .top_margin(8)
        .bottom_margin(8)
        .left_margin(10)
        .right_margin(10)
        .build();
    text_view.add_css_class("card");
    note_scroll.set_child(Some(&text_view));
    root.append(&note_scroll);

    let actions_row = Box::new(Orientation::Horizontal, 8);
    actions_row.set_halign(gtk4::Align::End);

    let cancel_btn = Button::builder()
        .label("Отмена")
        .css_classes(vec!["pill".to_string()])
        .build();

    let save_btn = Button::builder()
        .label("Сохранить")
        .css_classes(vec!["suggested-action".to_string(), "pill".to_string()])
        .build();

    actions_row.append(&cancel_btn);
    actions_row.append(&save_btn);
    root.append(&actions_row);

    let dlg_cancel = dialog.clone();
    cancel_btn.connect_clicked(move |_| {
        dlg_cancel.close();
    });

    let dlg_save = dialog.clone();
    let tv_ref = text_view.clone();
    save_btn.connect_clicked(move |_| {
        let buf = tv_ref.buffer();
        let note_text = buf
            .text(&buf.start_iter(), &buf.end_iter(), false)
            .to_string();

        {
            let conn = db_conn.borrow();
            let _ = AnnotationRepository::insert_note(
                &conn,
                book_id,
                chapter_index,
                page_index,
                Some(&selected_quote),
                Some(&note_text),
            );
        }

        on_note_saved();
        dlg_save.close();
    });

    dialog.set_content(Some(&root));
    text_view.grab_focus();
    dialog.present();
}
