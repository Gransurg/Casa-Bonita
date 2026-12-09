use adw::prelude::*;
use ebook_db::AnnotationRepository;
use ebook_parsers::ParsedBook;
use gtk4::{glib, Box, Widget};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use super::reader_layout::ReaderLayout;
use super::reader_nav::ReaderNavBar;
use super::reader_sidebar::ReaderSidebar;
use super::reader_state::ReaderState;
use crate::notes::attach_page_note_context_menu;
use crate::pagination::{estimate_remaining_minutes, paginate_chapter_content};
use crate::setting::settings_view::AppearanceSettings;

const NOTE_HIGHLIGHT_DURATION_MS: u64 = 2000;

pub fn create_reader_view<F>(
    book: &ParsedBook,
    book_id: i64,
    db_conn: Rc<RefCell<rusqlite::Connection>>,
    appearance: Rc<RefCell<AppearanceSettings>>,
    on_back_to_shelf: F,
) -> (
    Widget,
    Rc<dyn Fn()>,
    Rc<dyn Fn(usize, usize, Option<String>)>,
    Rc<dyn Fn()>,
)
where
    F: Fn() + 'static + Clone,
{
    let state = Rc::new(ReaderState::new(
        book,
        book_id,
        db_conn.clone(),
        appearance,
    ));
    let layout = ReaderLayout::new(&book.title, &book.author);
    layout.set_line_width(state.appearance.borrow().line_width);

    let sidebar_slot: Rc<RefCell<Option<Rc<ReaderSidebar>>>> = Rc::new(RefCell::new(None));
    let nav_slot: Rc<RefCell<Option<Rc<ReaderNavBar>>>> = Rc::new(RefCell::new(None));
    let pending_highlight: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));

    {
        let cb_back = on_back_to_shelf;

        layout.back_btn.connect_clicked(move |_| {
            cb_back();
        });
    }

    let chapters_ref: Rc<Vec<ebook_parsers::ParsedChapter>> = Rc::new(book.chapters.clone());
    let current_pages: Rc<RefCell<Vec<Vec<String>>>> = Rc::new(RefCell::new(Vec::new()));
    let loaded_chapter_idx: Rc<RefCell<Option<usize>>> = Rc::new(RefCell::new(None));

    {
        let ch = *state.current_chapter_idx.borrow();
        if ch < book.chapters.len() {
            let content = &book.chapters[ch].content;
            let computed_pages = paginate_chapter_content(content);
            *current_pages.borrow_mut() = computed_pages;
            *loaded_chapter_idx.borrow_mut() = Some(ch);
        }
    }

    {
        let state_for_bm = state.clone();
        let db_for_bm = db_conn.clone();
        let sb_for_bm = sidebar_slot.clone();
        let ch_list_for_bm = chapters_ref.clone();

        layout.chapter_bookmark_btn.connect_clicked(move |_| {
            let ch_idx = *state_for_bm.current_chapter_idx.borrow();
            let pg_idx = *state_for_bm.current_page_idx.borrow();
            let ch_title = ch_list_for_bm
                .get(ch_idx)
                .map(|c| c.title.trim())
                .filter(|t| !t.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| format!("Глава {}", ch_idx + 1));

            let bookmark_label = format!("Закладка · {} (стр. {})", ch_title, pg_idx + 1);

            {
                let conn = db_for_bm.borrow();
                let _ = AnnotationRepository::insert_note(
                    &conn,
                    state_for_bm.book_id,
                    ch_idx,
                    pg_idx,
                    None,
                    Some(&bookmark_label),
                );
            }

            if let Some(sb) = sb_for_bm.borrow().as_ref() {
                sb.refresh_notes();
            }
        });
    }

    let render_current_page = {
        let state_ref = state.clone();
        let loaded_ch_ref = loaded_chapter_idx.clone();
        let pages_ref = current_pages.clone();
        let ch_list = chapters_ref.clone();
        let heading_ref = layout.chapter_heading.clone();
        let p_box = layout.paragraphs_box.clone();
        let scroll_ref = layout.text_scroll.clone();
        let sb_slot = sidebar_slot.clone();
        let nav_s = nav_slot.clone();
        let highlight_ref = pending_highlight.clone();

        Rc::new(move || {
            let ch_idx = *state_ref.current_chapter_idx.borrow();

            if *loaded_ch_ref.borrow() != Some(ch_idx) {
                let (title, content) = match ch_list.get(ch_idx) {
                    Some(ch) => (ch.title.as_str(), ch.content.as_str()),
                    None => ("Конец книги", "Больше нет страниц."),
                };

                heading_ref.set_label(title);
                let computed = paginate_chapter_content(content);
                *pages_ref.borrow_mut() = computed;
                *loaded_ch_ref.borrow_mut() = Some(ch_idx);
            }

            if let Some(sb) = sb_slot.borrow().as_ref() {
                sb.highlight_chapter(ch_idx);
            }

            let pages = pages_ref.borrow();
            let total_pages = pages.len().max(1);
            let mut pg_idx = *state_ref.current_page_idx.borrow();
            if pg_idx >= total_pages {
                pg_idx = total_pages - 1;
                *state_ref.current_page_idx.borrow_mut() = pg_idx;
            }

            while let Some(child) = p_box.first_child() {
                p_box.remove(&child);
            }

            let on_note_saved: Rc<dyn Fn()> = {
                let sb_for_save = sb_slot.clone();
                Rc::new(move || {
                    if let Some(sb) = sb_for_save.borrow().as_ref() {
                        sb.refresh_notes();
                    }
                })
            };

            attach_page_note_context_menu(
                &p_box,
                state_ref.book_id,
                ch_idx,
                pg_idx,
                state_ref.db_conn.clone(),
                on_note_saved.clone(),
            );

            let highlight_query = highlight_ref.borrow_mut().take();
            let mut matched_label: Option<gtk4::Label> = None;

            if let Some(page_paragraphs) = pages.get(pg_idx) {
                if pg_idx == 0 && page_paragraphs.is_empty() {
                    let empty_lbl = gtk4::Label::builder()
                        .label("В этой главе нет текста.")
                        .halign(gtk4::Align::Start)
                        .css_classes(vec![
                            "dim-label".to_string(),
                            "body".to_string(),
                            "reader-body-text".to_string(),
                        ])
                        .build();
                    p_box.append(&empty_lbl);
                } else {
                    for para in page_paragraphs {
                        let mut is_highlighted = false;
                        let mut markup_text = None;

                        if let Some(ref needle) = highlight_query {
                            if matched_label.is_none() && para.contains(needle.as_str()) {
                                is_highlighted = true;
                                if let Some(byte_idx) = para.find(needle.as_str()) {
                                    let before = &para[..byte_idx];
                                    let target = &para[byte_idx..byte_idx + needle.len()];
                                    let after = &para[byte_idx + needle.len()..];

                                    let escaped_before = glib::markup_escape_text(before);
                                    let escaped_target = glib::markup_escape_text(target);
                                    let escaped_after = glib::markup_escape_text(after);

                                    markup_text = Some(format!(
                                        "{}<span background=\"#ffe066\" color=\"#000000\">{}</span>{}",
                                        escaped_before, escaped_target, escaped_after
                                    ));
                                }
                            }
                        }

                        let lbl_builder = gtk4::Label::builder()
                            .selectable(true)
                            .wrap(true)
                            .halign(gtk4::Align::Start)
                            .css_classes(vec!["body".to_string(), "reader-body-text".to_string()]);

                        let lbl = if let Some(ref markup) = markup_text {
                            lbl_builder.use_markup(true).label(markup).build()
                        } else {
                            lbl_builder.label(para).build()
                        };

                        if is_highlighted {
                            matched_label = Some(lbl.clone());
                            let lbl_timer = lbl.clone();
                            let original_para = para.clone();
                            glib::timeout_add_local_once(
                                Duration::from_millis(NOTE_HIGHLIGHT_DURATION_MS),
                                move || {
                                    lbl_timer.set_use_markup(false);
                                    lbl_timer.set_text(&original_para);
                                },
                            );
                        }

                        p_box.append(&lbl);
                    }
                }
            }

            let remaining_minutes = estimate_remaining_minutes(&pages, pg_idx);
            let progress_percentage = state_ref.compute_percentage(total_pages);

            if let Some(nav) = nav_s.borrow().as_ref() {
                nav.update(
                    pg_idx,
                    total_pages,
                    remaining_minutes,
                    progress_percentage,
                );
                nav.reset_scroll_and_show(&scroll_ref);
            }

            if let Some(target_lbl) = matched_label {
                let scroll_for_idle = scroll_ref.clone();
                let box_for_idle = p_box.clone();

                glib::idle_add_local_once(move || {
                    let scroll_clone = scroll_for_idle.clone();
                    let box_clone = box_for_idle.clone();
                    let lbl_clone = target_lbl.clone();

                    glib::idle_add_local_once(move || {
                        if lbl_clone.root().is_some()
                            && box_clone.root().is_some()
                            && lbl_clone.is_realized()
                        {
                            let point = gtk4::graphene::Point::new(0.0, 0.0);
                            if let Some(transformed_point) =
                                lbl_clone.compute_point(&box_clone, &point)
                            {
                                let y = transformed_point.y() as f64;
                                let adj = scroll_clone.vadjustment();
                                let max_val = (adj.upper() - adj.page_size()).max(adj.lower());
                                let desired = (y - adj.page_size() * 0.25)
                                    .max(adj.lower())
                                    .min(max_val);
                                adj.set_value(desired);
                            }
                        }
                    });
                });
            }

            state_ref.save(total_pages);
        })
    };

    let on_prev_page = {
        let state_ref = state.clone();
        let render_cb = render_current_page.clone();
        Rc::new(move || {
            let current = *state_ref.current_page_idx.borrow();
            if current > 0 {
                *state_ref.current_page_idx.borrow_mut() = current - 1;
                render_cb();
            }
        })
    };

    let on_next_page = {
        let state_ref = state.clone();
        let pages_ref = current_pages.clone();
        let render_cb = render_current_page.clone();
        Rc::new(move || {
            let current = *state_ref.current_page_idx.borrow();
            let total_pages = pages_ref.borrow().len().max(1);
            if current + 1 < total_pages {
                *state_ref.current_page_idx.borrow_mut() = current + 1;
                render_cb();
            }
        })
    };

    let nav_bar = Rc::new(ReaderNavBar::new(
        &layout.text_scroll,
        on_prev_page,
        on_next_page,
    ));

    if let Some(text_container) = layout.root.first_child().and_downcast::<Box>() {
        text_container.append(&nav_bar.widget);
    }
    *nav_slot.borrow_mut() = Some(nav_bar);

    let on_chapter_selected = {
        let state_ref = state.clone();
        let render_cb = render_current_page.clone();

        Rc::new(move |new_chapter_idx: usize| {
            *state_ref.current_chapter_idx.borrow_mut() = new_chapter_idx;
            *state_ref.current_page_idx.borrow_mut() = 0;
            render_cb();
        })
    };

    let on_jump_to_note = {
        let state_ref = state.clone();
        let render_cb = render_current_page.clone();
        let highlight_ref = pending_highlight.clone();

        Rc::new(
            move |target_chapter: usize, target_page: usize, target_quote: Option<String>| {
                let max_chapter = state_ref.total_chapters.saturating_sub(1);
                let clamped_chapter = if state_ref.total_chapters > 0 {
                    target_chapter.min(max_chapter)
                } else {
                    0
                };

                *highlight_ref.borrow_mut() = target_quote
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());

                *state_ref.current_chapter_idx.borrow_mut() = clamped_chapter;
                *state_ref.current_page_idx.borrow_mut() = target_page;
                render_cb();
            },
        )
    };

    let reader_sidebar = Rc::new(ReaderSidebar::new(
        book,
        book_id,
        db_conn,
        on_chapter_selected,
        on_jump_to_note.clone(),
    ));

    {
        let sb_for_hide = reader_sidebar.clone();
        reader_sidebar.hide_sidebar_btn.connect_clicked(move |_| {
            sb_for_hide.toggle();
        });
    }

    let sidebar_widget = reader_sidebar.widget.clone();
    *sidebar_slot.borrow_mut() = Some(reader_sidebar);

    render_current_page();

    layout.root.prepend(&sidebar_widget);

    let refresh_cb: Rc<dyn Fn()> = {
        let clamp_ref = layout.clamp.clone();
        let state_ref = state.clone();
        Rc::new(move || {
            let width = state_ref.appearance.borrow().line_width.width_px();
            clamp_ref.set_maximum_size(width);
        })
    };

    let toggle_sidebar_cb: Rc<dyn Fn()> = {
        let sb_slot = sidebar_slot.clone();
        Rc::new(move || {
            if let Some(sb) = sb_slot.borrow().as_ref() {
                sb.toggle();
            }
        })
    };

    (
        layout.root.upcast(),
        refresh_cb,
        on_jump_to_note,
        toggle_sidebar_cb,
    )
}
