use crate::core::diary::Diary;
use crate::core::llm::TranslateProvider;
use crate::core::press::{DOUBLE_PRESS_WINDOW_MS, DoublePressGuard};
use std::sync::RwLock;

pub struct AppState {
    pub diary: std::sync::Mutex<Diary>,
    pub db_path: std::path::PathBuf,
    provider: RwLock<TranslateProvider>,
    /// Double-press recognizer of ⌘C/⌃C (the translation hotkey).
    pub press_guard: std::sync::Mutex<DoublePressGuard>,
}

impl AppState {
    pub fn new(db_path: std::path::PathBuf, diary: Diary, provider: TranslateProvider) -> Self {
        Self {
            diary: std::sync::Mutex::new(diary),
            db_path,
            provider: RwLock::new(provider),
            press_guard: std::sync::Mutex::new(DoublePressGuard::new(DOUBLE_PRESS_WINDOW_MS)),
        }
    }

    /// A separate connection for settings: the settings window must not be
    /// blocked behind the diary mutex while a translation is running (up to
    /// the 30 s LLM timeout).
    pub fn settings_connection(&self) -> rusqlite::Result<rusqlite::Connection> {
        rusqlite::Connection::open(&self.db_path)
    }

    pub fn provider_snapshot(&self) -> TranslateProvider {
        self.provider.read().expect("provider lock").clone()
    }

    pub fn replace_provider(&self, provider: TranslateProvider) {
        *self.provider.write().expect("provider lock") = provider;
    }
}

pub fn provider_from(base_url: &str, api_key: &str, model: &str) -> TranslateProvider {
    TranslateProvider::new(base_url.into(), api_key.into(), model.into())
}
