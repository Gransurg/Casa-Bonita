pub mod settings_storage;
pub mod settings_view;

pub use settings_storage::{load_appearance_settings, save_appearance_settings};
pub use settings_view::{
    create_appearance_popover, AppearanceSettings, LineWidthMode, ReadingTheme,
};
