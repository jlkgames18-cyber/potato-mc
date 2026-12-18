//! PotatoMc core: all launcher logic, independent of the UI layer.
pub mod accounts;
pub mod auth;
pub mod config;
pub mod error;
pub mod http;
pub mod i18n;
pub mod java;
pub mod javadetect;
pub mod jvm;
pub mod launcher;
pub mod loaders;
pub mod logger;
pub mod mods;
pub mod paths;
pub mod potato;
pub mod process;
pub mod version;

pub use error::{Error, Result};
pub use launcher::Core;
