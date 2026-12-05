use adw::prelude::*;
use ebook_db::AnnotationRecord;
use gtk4::{Box, Button, GestureClick, Label, Orientation, Widget};
use std::rc::Rc;

pub fn build_note_card(
    record: &AnnotationRecord,
    chapter_title: &str,
    on_jump: Rc<dyn Fn()>,
    on_delete: Rc<dyn Fn()>,
) -> Widget {
    let card_box = Box::new(Orientation::Vertical, 6);
    card_box.add_css_class("note-card");

    let top_row = Box::new(Orientation::Horizontal, 6);
    top_row.set_valign(gtk4::Align::Center);

    let chapter_lbl = Label::builder()
        .label(chapter_title)
        .halign(gtk4::Align::Start)
        .hexpand(true)
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .css_classes(vec!["heading".to_string()])
        .build();

    let delete_btn = Button::builder()
        .icon_name("user-trash-symbolic")
        .tooltip_text("Удалить заметку")
        .css_classes(vec!["flat".to_string(), "circular".to_string()])
        .build();

    top_row.append(&chapter_lbl);
    top_row.append(&delete_btn);
    card_box.append(&top_row);

    if let Some(ref quote) = record.text_content {
        let trimmed_quote = quote.trim();
        if !trimmed_quote.is_empty() {
            let quote_lbl = Label::builder()
                .label(&format!("«{}»", trimmed_quote))
                .wrap(true)
                .halign(gtk4::Align::Start)
                .css_classes(vec!["body".to_string()])
                .build();
            card_box.append(&quote_lbl);
        }
    }

    if let Some(ref note_text) = record.note_content {
        let trimmed_note = note_text.trim();
        if !trimmed_note.is_empty() {
            let note_lbl = Label::builder()
                .label(trimmed_note)
                .wrap(true)
                .halign(gtk4::Align::Start)
                .css_classes(vec!["dim-label".to_string()])
                .build();
            card_box.append(&note_lbl);
        }
    }

    let meta_text = format!("Страница {}", record.page_index + 1);
    let meta_lbl = Label::builder()
        .label(&meta_text)
        .halign(gtk4::Align::Start)
        .css_classes(vec!["caption".to_string(), "dim-label".to_string()])
        .margin_top(2)
        .build();
    card_box.append(&meta_lbl);

    let del_gesture = GestureClick::new();
    del_gesture.set_button(1);
    let cb_del = on_delete;
    del_gesture.connect_pressed(move |gesture, _, _, _| {
        cb_del();
        gesture.set_state(gtk4::EventSequenceState::Claimed);
    });
    delete_btn.add_controller(del_gesture);
    delete_btn.connect_clicked(|_| {});

    let card_click = GestureClick::new();
    card_click.set_button(1);
    let cb_jump = on_jump;
    card_click.connect_released(move |_, _, _, _| {
        cb_jump();
    });
    card_box.add_controller(card_click);

    card_box.upcast()
}
