//! `dropet-cli`: native terminal host, CLI flags and app services shared with other native
//! hosts.

pub mod app;
pub mod config;
pub mod sound;
pub mod terminal;

pub use app::app_main;
pub use config::{load_config, AppConfig};
