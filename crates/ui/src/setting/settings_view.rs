use adw::prelude::*;
use gtk4::{
    gdk, Box, Button, DropDown, Label, Orientation, Separator, StringList, Widget,
};
use gtk4_layer_shell::{Edge, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadingTheme {
    Light,
    Sepia,
    Dark,
}

impl ReadingTheme {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Sepia => "sepia",
            Self::Dark => "dark",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Light => "Светлая",
            Self::Sepia => "Сепия",
            Self::Dark => "Тёмная",
        }
    }

    pub fn card_css_class(&self) -> &'static str {
        match self {
            Self::Light => "theme-card-light",
            Self::Sepia => "theme-card-sepia",
            Self::Dark => "theme-card-dark",
        }
    }

    pub fn app_css_class(&self) -> &'static str {
        match self {
            Self::Light => "app-theme-light",
            Self::Sepia => "app-theme-sepia",
            Self::Dark => "app-theme-dark",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineWidthMode {
    Comfortable,
    Compact,
    Wide,
}

impl LineWidthMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Comfortable => "comfortable",
            Self::Compact => "compact",
            Self::Wide => "wide",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Comfortable => "Комфортная",
            Self::Compact => "Узкая",
            Self::Wide => "Широкая",
        }
    }

    pub fn width_px(&self) -> i32 {
        match self {
            Self::Compact => 520,
            Self::Comfortable => 640,
            Self::Wide => 840,
        }
    }

    pub fn next(&self) -> Self {
        match self {
            Self::Comfortable => Self::Wide,
            Self::Wide => Self::Compact,
            Self::Compact => Self::Comfortable,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppearanceSettings {
    pub theme: ReadingTheme,
    pub font_family: String,
    pub font_size_px: i32,
    pub line_width: LineWidthMode,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: ReadingTheme::Light,
            font_family: "Literata".to_string(),
            font_size_px: 19,
            line_width: LineWidthMode::Comfortable,
        }
    }
}

pub const AVAILABLE_FONTS: &[&str] = &[
    "Literata",
    "Georgia",
    "Merriweather",
    "Liberation Serif",
    "Sans",
];

pub const MIN_FONT_SIZE_PX: i32 = 12;
pub const MAX_FONT_SIZE_PX: i32 = 36;

pub fn create_appearance_popover<F>(
    parent: &Widget,
    initial: AppearanceSettings,
    on_change: F,
) -> gtk4::Window
where
    F: Fn(AppearanceSettings) + 'static,
{
    let window = gtk4::Window::builder()
        .decorated(false)
        .resizable(false)
        .default_width(340)
        .build();

    window.init_layer_shell();
    window.set_layer(Layer::Overlay);
    window.set_anchor(Edge::Top, true);
    window.set_anchor(Edge::Right, true);
    window.set_margin(Edge::Top, 56);
    window.set_margin(Edge::Right, 16);

    let state = Rc::new(RefCell::new(initial));
    let on_change = Rc::new(on_change);

    let root = Box::new(Orientation::Vertical, 16);
    root.set_margin_start(20);
    root.set_margin_end(20);
    root.set_margin_top(18);
    root.set_margin_bottom(18);
    root.set_width_request(340);

    let header = Box::new(Orientation::Horizontal, 8);
    let title = Label::builder()
        .label("Внешний вид")
        .halign(gtk4::Align::Start)
        .hexpand(true)
        .css_classes(vec!["appearance-title".to_string()])
        .build();

    let close_btn = Button::builder()
        .icon_name("window-close-symbolic")
        .tooltip_text("Закрыть")
        .css_classes(vec![
            "flat".to_string(),
            "circular".to_string(),
            "appearance-close-btn".to_string(),
        ])
        .build();

    let window_for_close = window.clone();
    close_btn.connect_clicked(move |_| {
        window_for_close.set_visible(false);
    });

    header.append(&title);
    header.append(&close_btn);
    root.append(&header);

    let theme_caption = Label::builder()
        .label("ТЕМА ЧТЕНИЯ")
        .halign(gtk4::Align::Start)
        .css_classes(vec!["appearance-section-label".to_string()])
        .build();
    root.append(&theme_caption);

    let themes_row = Box::new(Orientation::Horizontal, 10);
    themes_row.set_homogeneous(true);

    let mut theme_buttons: Vec<(ReadingTheme, Button)> = Vec::new();
    for theme in [ReadingTheme::Light, ReadingTheme::Sepia, ReadingTheme::Dark] {
        let card_box = Box::new(Orientation::Vertical, 4);
        card_box.set_halign(gtk4::Align::Fill);
        card_box.set_valign(gtk4::Align::Center);

        let aa_label = Label::builder()
            .label("Aa")
            .halign(gtk4::Align::Center)
            .css_classes(vec!["theme-preview-aa".to_string()])
            .build();

        let name_label = Label::builder()
            .label(theme.label())
            .halign(gtk4::Align::Start)
            .margin_start(10)
            .css_classes(vec!["theme-preview-name".to_string()])
            .build();

        card_box.append(&aa_label);
        card_box.append(&name_label);

        let btn = Button::builder()
            .child(&card_box)
            .height_request(76)
            .css_classes(vec![
                "theme-card-btn".to_string(),
                theme.card_css_class().to_string(),
            ])
            .build();

        themes_row.append(&btn);
        theme_buttons.push((theme, btn));
    }
    root.append(&themes_row);

    let font_caption = Label::builder()
        .label("Шрифт")
        .halign(gtk4::Align::Start)
        .margin_top(4)
        .css_classes(vec!["appearance-field-label".to_string()])
        .build();
    root.append(&font_caption);

    let mut font_options: Vec<String> = AVAILABLE_FONTS.iter().map(|&s| s.to_string()).collect();
    let initial_font = state.borrow().font_family.clone();
    let mut active_font_idx: u32 = 0;

    if let Some(pos) = font_options.iter().position(|f| f == &initial_font) {
        active_font_idx = pos as u32;
    } else if !initial_font.is_empty() {
        font_options.push(initial_font);
        active_font_idx = (font_options.len() - 1) as u32;
    }

    let font_refs: Vec<&str> = font_options.iter().map(String::as_str).collect();
    let string_list = StringList::new(&font_refs);
    let font_dropdown = DropDown::new(Some(string_list), gtk4::Expression::NONE);
    font_dropdown.set_selected(active_font_idx);
    font_dropdown.add_css_class("appearance-font-dropdown");
    font_dropdown.set_height_request(46);
    root.append(&font_dropdown);

    let size_caption = Label::builder()
        .label("Размер текста")
        .halign(gtk4::Align::Start)
        .margin_top(4)
        .css_classes(vec!["appearance-field-label".to_string()])
        .build();
    root.append(&size_caption);

    let size_row = Box::new(Orientation::Horizontal, 12);
    size_row.set_valign(gtk4::Align::Center);

    let dec_btn = Button::builder()
        .label("A–")
        .width_request(76)
        .height_request(46)
        .css_classes(vec!["appearance-step-btn".to_string()])
        .build();

    let value_box = Box::new(Orientation::Horizontal, 6);
    value_box.set_hexpand(true);
    value_box.set_halign(gtk4::Align::Center);
    value_box.set_valign(gtk4::Align::Center);

    let px_num_label = Label::builder()
        .label(&state.borrow().font_size_px.to_string())
        .css_classes(vec!["appearance-size-value".to_string()])
        .build();

    let px_unit_label = Label::builder()
        .label("px")
        .css_classes(vec!["appearance-size-unit".to_string(), "dim-label".to_string()])
        .build();

    value_box.append(&px_num_label);
    value_box.append(&px_unit_label);

    let inc_btn = Button::builder()
        .label("A+")
        .width_request(76)
        .height_request(46)
        .css_classes(vec!["appearance-step-btn".to_string()])
        .build();

    size_row.append(&dec_btn);
    size_row.append(&value_box);
    size_row.append(&inc_btn);
    root.append(&size_row);

    // Разделитель
    let separator = Separator::new(Orientation::Horizontal);
    separator.set_margin_top(4);
    separator.set_margin_bottom(2);
    root.append(&separator);

    let width_row = Box::new(Orientation::Horizontal, 12);
    width_row.set_valign(gtk4::Align::Center);

    let width_label = Label::builder()
        .label("Ширина строки")
        .halign(gtk4::Align::Start)
        .hexpand(true)
        .css_classes(vec!["appearance-field-label".to_string()])
        .build();

    let width_value_btn = Button::builder()
        .label(state.borrow().line_width.label())
        .css_classes(vec!["flat".to_string(), "appearance-width-btn".to_string()])
        .build();

    width_row.append(&width_label);
    width_row.append(&width_value_btn);
    root.append(&width_row);

    let sync_ui = {
        let state_ref = state.clone();
        let theme_btns = theme_buttons.clone();
        let num_lbl = px_num_label.clone();
        let width_btn = width_value_btn.clone();
        let dec = dec_btn.clone();
        let inc = inc_btn.clone();

        Rc::new(move || {
            let s = state_ref.borrow();
            for (t, btn) in &theme_btns {
                if *t == s.theme {
                    btn.add_css_class("is-selected");
                } else {
                    btn.remove_css_class("is-selected");
                }
            }
            num_lbl.set_label(&s.font_size_px.to_string());
            width_btn.set_label(s.line_width.label());
            dec.set_sensitive(s.font_size_px > MIN_FONT_SIZE_PX);
            inc.set_sensitive(s.font_size_px < MAX_FONT_SIZE_PX);
        })
    };

    sync_ui();

    for (theme, btn) in theme_buttons {
        let state_ref = state.clone();
        let sync = sync_ui.clone();
        let cb = on_change.clone();
        btn.connect_clicked(move |_| {
            let updated = {
                let mut s = state_ref.borrow_mut();
                s.theme = theme;
                s.clone()
            };
            cb(updated);
            sync();
        });
    }

    {
        let state_ref = state.clone();
        let cb = on_change.clone();
        let options_rc = Rc::new(font_options);
        let guard = Rc::new(Cell::new(false));

        font_dropdown.connect_selected_notify(move |dd| {
            if guard.get() {
                return;
            }
            let idx = dd.selected() as usize;
            if let Some(font_name) = options_rc.get(idx) {
                let updated = {
                    let mut s = state_ref.borrow_mut();
                    if s.font_family == *font_name {
                        return;
                    }
                    s.font_family = font_name.clone();
                    s.clone()
                };
                guard.set(true);
                cb(updated);
                guard.set(false);
            }
        });
    }

    {
        let state_ref = state.clone();
        let sync = sync_ui.clone();
        let cb = on_change.clone();
        dec_btn.connect_clicked(move |_| {
            let updated = {
                let mut s = state_ref.borrow_mut();
                if s.font_size_px <= MIN_FONT_SIZE_PX {
                    return;
                }
                s.font_size_px -= 1;
                s.clone()
            };
            cb(updated);
            sync();
        });
    }

    {
        let state_ref = state.clone();
        let sync = sync_ui.clone();
        let cb = on_change.clone();
        inc_btn.connect_clicked(move |_| {
            let updated = {
                let mut s = state_ref.borrow_mut();
                if s.font_size_px >= MAX_FONT_SIZE_PX {
                    return;
                }
                s.font_size_px += 1;
                s.clone()
            };
            cb(updated);
            sync();
        });
    }

    {
        let state_ref = state.clone();
        let sync = sync_ui.clone();
        let cb = on_change.clone();
        width_value_btn.connect_clicked(move |_| {
            let updated = {
                let mut s = state_ref.borrow_mut();
                s.line_width = s.line_width.next();
                s.clone()
            };
            cb(updated);
            sync();
        });
    }

    window.set_child(Some(&root));

    let key_controller = gtk4::EventControllerKey::new();
    {
        let win = window.clone();
        key_controller.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                win.set_visible(false);
                return gtk4::glib::Propagation::Stop;
            }
            gtk4::glib::Propagation::Proceed
        });
    }
    window.add_controller(key_controller);

    let focus_controller = gtk4::EventControllerFocus::new();
    {
        let win = window.clone();
        focus_controller.connect_leave(move |_| {
            win.set_visible(false);
        });
    }
    window.add_controller(focus_controller);

    if let Some(root_widget) = parent.root() {
        if let Some(parent_window) = root_widget.downcast_ref::<gtk4::Window>() {
            let _ = parent_window;
        }
    }

    window
}
