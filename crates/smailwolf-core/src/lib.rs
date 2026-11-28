//! Pure-Rust core library for Smailwolf M3 / M3 Pro wireless gaming mice (YJX V348 protocol).

pub mod config;
pub mod demo;
pub mod keycodes;
pub mod models;
pub mod protocol;
pub mod registry;

pub const APP_NAME: &str = "Smailwolf Hub";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BACKUP_SCHEMA: &str = "smailwolf-hub-backup-v1";
