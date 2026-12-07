use adw::prelude::*;
use gtk4::{
    glib, Box, Button, Label, Orientation, ProgressBar, Revealer, RevealerTransitionType,
    ScrolledWindow, Widget,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

const SCROLL_IDLE_HIDE_MS: u64 = 250;

pub struct ReaderNavBar {
    pub widget: Widget,
    revealer: Revealer,
    progress_bar: ProgressBar,
    book_progress_lbl: Label,
    chapter_time_lbl: Label,
    prev_btn: Button,
    next_btn: Button,
    counter_lbl: Label,
    suppress_scroll_hide: Rc<Cell<bool>>,
}

impl ReaderNavBar {
    pub fn new(
        scroll: &ScrolledWindow,
        on_prev_page: Rc<dyn Fn()>,
        on_next_page: Rc<dyn Fn()>,
    ) -> Self {
        let footer_container = Box::new(Orientation::Vertical, 0);
        footer_container.set_hexpand(true);

        let progress_bar = ProgressBar::new();
        progress_bar.set_hexpand(true);
        progress_bar.add_css_class("reader-bottom-progress");
        footer_container.append(&progress_bar);

        let nav_bar = Box::new(Orientation::Horizontal, 16);
        nav_bar.set_margin_start(24);
        nav_bar.set_margin_end(24);
        nav_bar.set_margin_top(10);
        nav_bar.set_margin_bottom(14);
        nav_bar.set_halign(gtk4::Align::Fill);

        let left_box = Box::new(Orientation::Horizontal, 18);
        left_box.set_valign(gtk4::Align::Center);
        left_box.set_hexpand(true);
        left_box.set_halign(gtk4::Align::Start);

        let book_progress_lbl = Label::builder()
            .label("0% книги")
            .css_classes(vec!["caption".to_string(), "reader-meta-text".to_string()])
            .build();

        let chapter_time_lbl = Label::builder()
            .css_classes(vec![
                "caption".to_string(),
                "dim-label".to_string(),
                "reader-meta-text".to_string(),
            ])
            .build();

        left_box.append(&book_progress_lbl);
        left_box.append(&chapter_time_lbl);

        let center_box = Box::new(Orientation::Horizontal, 10);
        center_box.set_valign(gtk4::Align::Center);
        center_box.set_halign(gtk4::Align::Center);

        let prev_btn = Button::builder()
            .icon_name("go-previous-symbolic")
            .tooltip_text("Предыдущая страница")
            .css_classes(vec!["reader-arrow-btn".to_string()])
            .build();

        let counter_lbl = Label::builder()
            .label("1 / 1")
            .width_chars(7)
            .halign(gtk4::Align::Center)
            .css_classes(vec!["caption".to_string(), "reader-page-counter".to_string()])
            .build();

        let next_btn = Button::builder()
            .icon_name("go-next-symbolic")
            .tooltip_text("Следующая страница")
            .css_classes(vec!["reader-arrow-btn".to_string()])
            .build();

        center_box.append(&prev_btn);
        center_box.append(&counter_lbl);
        center_box.append(&next_btn);

        let right_spacer = Box::new(Orientation::Horizontal, 0);
        right_spacer.set_hexpand(true);

        nav_bar.append(&left_box);
        nav_bar.append(&center_box);
        nav_bar.append(&right_spacer);
        footer_container.append(&nav_bar);

        let revealer = Revealer::builder()
            .transition_type(RevealerTransitionType::SlideUp)
            .transition_duration(180)
            .child(&footer_container)
            .reveal_child(true)
            .build();

        prev_btn.connect_clicked(move |_| {
            on_prev_page();
        });

        next_btn.connect_clicked(move |_| {
            on_next_page();
        });

        let scroll_generation = Rc::new(Cell::new(0_u64));
        let suppress_scroll_hide = Rc::new(Cell::new(false));

        {
            let rev = revealer.clone();
            let gen_cell = scroll_generation.clone();
            let suppress = suppress_scroll_hide.clone();

            scroll.vadjustment().connect_value_changed(move |_| {
                if suppress.get() {
                    return;
                }

                rev.set_reveal_child(false);
                let next_gen = gen_cell.get().wrapping_add(1);
                gen_cell.set(next_gen);

                let rev_timer = rev.clone();
                let gen_timer = gen_cell.clone();
                glib::timeout_add_local_once(
                    Duration::from_millis(SCROLL_IDLE_HIDE_MS),
                    move || {
                        if gen_timer.get() == next_gen {
                            rev_timer.set_reveal_child(true);
                        }
                    },
                );
            });
        }

        let widget = revealer.clone().upcast();

        Self {
            widget,
            revealer,
            progress_bar,
            book_progress_lbl,
            chapter_time_lbl,
            prev_btn,
            next_btn,
            counter_lbl,
            suppress_scroll_hide,
        }
    }

    pub fn update(
        &self,
        page_idx: usize,
        total_pages: usize,
        remaining_minutes: usize,
        progress_percentage: f64,
    ) {
        self.prev_btn.set_sensitive(page_idx > 0);
        self.next_btn.set_sensitive(page_idx + 1 < total_pages);

        let clamped_pct = progress_percentage.clamp(0.0, 100.0);
        self.progress_bar.set_fraction(clamped_pct / 100.0);
        self.book_progress_lbl
            .set_label(&format!("{}% книги", clamped_pct.round() as usize));

        if remaining_minutes == 0 {
            self.chapter_time_lbl.set_label("");
            self.chapter_time_lbl.set_visible(false);
        } else {
            self.chapter_time_lbl.set_visible(true);
            self.chapter_time_lbl
                .set_label(&format!("До конца главы ~{} мин", remaining_minutes));
        }

        self.counter_lbl
            .set_label(&format!("{} / {}", page_idx + 1, total_pages));
    }

    pub fn reset_scroll_and_show(&self, scroll: &ScrolledWindow) {
        self.suppress_scroll_hide.set(true);
        scroll.vadjustment().set_value(0.0);
        self.suppress_scroll_hide.set(false);
        self.revealer.set_reveal_child(true);
    }
}
