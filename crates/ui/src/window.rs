use adw::prelude::*;
use adw::ApplicationWindow;
use gtk4::gdk::Display;
use gtk4::{CssProvider, Orientation};

pub fn load_css() {
    let provider = CssProvider::new();
    provider.load_from_string(include_str!("../../../assets/styles/style.css"));

    if let Some(display) = Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

pub fn apply_global_appearance(
    window: &ApplicationWindow,
    dynamic_provider: &CssProvider,
    settings: &crate::setting::AppearanceSettings,
) {
    for cls in ["app-theme-light", "app-theme-sepia", "app-theme-dark"] {
        window.remove_css_class(cls);
    }
    window.add_css_class(settings.theme.app_css_class());

    let css = format!(
        "* {{ font-family: \"{}\"; }}\n\
         window, .body, label {{ font-size: {}px; }}",
        settings.font_family.replace('"', ""),
        settings.font_size_px
    );
    dynamic_provider.load_from_string(&css);
}

pub fn create_main_window(
    app: &adw::Application,
    appearance_settings: &crate::setting::AppearanceSettings,
) -> (ApplicationWindow, CssProvider, gtk4::Box, gtk4::Box) {
    let window = ApplicationWindow::builder()
        .application(app)
        .default_width(1200)
        .default_height(750)
        .title("Casa-Bonita")
        .build();

    let dynamic_css_provider = CssProvider::new();
    if let Some(display) = Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &dynamic_css_provider,
            gtk4::STYLE_PROVIDER_PRIORITY_USER,
        );
    }
    apply_global_appearance(&window, &dynamic_css_provider, appearance_settings);

    let root_box = gtk4::Box::new(Orientation::Horizontal, 0);
    let main_area = gtk4::Box::new(Orientation::Vertical, 0);
    main_area.set_hexpand(true);

    (window, dynamic_css_provider, root_box, main_area)
}
