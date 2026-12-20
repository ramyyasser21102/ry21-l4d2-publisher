use std::sync::{atomic::AtomicBool, OnceLock};

use serde::Serialize;
use tauri::{Emitter, WebviewWindow, Wry};

use crate::{AddonFile, WorkshopItem};

pub struct WrappedWebview {
	window: OnceLock<WebviewWindow<Wry>>,
}
impl WrappedWebview {
	pub fn pending() -> Self {
		Self { window: OnceLock::new() }
	}

	pub fn init(&self, window: WebviewWindow<Wry>) {
		self.window.set(window).ok();
	}

	pub fn emit<D: Serialize + Clone + Send + 'static>(&self, event: &'static str, payload: Option<D>) {
		ignore! { self.window().emit(event, &payload) };
	}

	pub fn window(&self) -> &WebviewWindow<Wry> {
		self.window.wait()
	}
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub enum Addon {
	Installed(AddonFile),
	Workshop(WorkshopItem),
}
impl Addon {
	#[inline(always)]
	pub fn installed(&self) -> &AddonFile {
		match self {
			Addon::Installed(addon) => addon,
			Addon::Workshop(_) => unreachable!(),
		}
	}
}
impl From<AddonFile> for Addon {
	fn from(installed: AddonFile) -> Self {
		Addon::Installed(installed)
	}
}
impl From<WorkshopItem> for Addon {
	fn from(item: WorkshopItem) -> Self {
		Addon::Workshop(item)
	}
}

pub struct ErrorReporter;
impl<R: tauri::Runtime> tauri::plugin::Plugin<R> for ErrorReporter {
	fn initialization_script(&self) -> Option<String> {
		Some(include_str!("../../app/plugins/ErrorReporter.js").replacen(
			"{$_DEBUG_MODE_$}",
			if cfg!(debug_assertions) { "true" } else { "false" },
			1,
		))
	}

	fn name(&self) -> &'static str {
		"ErrorReporter"
	}
}

#[tauri::command]
pub fn js_error(message: String, stack: String) {
	eprintln!("\n=== JavaScript Error! ===");
	eprintln!("{}", message);
	eprintln!("{}\n", stack);
}

#[tauri::command]
pub fn error(message: String) {
	eprintln!("[WebView] [ERROR] {}", message);
}

#[tauri::command]
pub fn info(message: String) {
	println!("[WebView] [INFO] {}", message);
}

#[tauri::command]
pub fn warn(message: String) {
	println!("[WebView] [WARN] {}", message);
}

static RELOADED: AtomicBool = AtomicBool::new(false);
#[tauri::command]
pub fn reloaded() {
	if RELOADED.fetch_or(true, std::sync::atomic::Ordering::SeqCst) {
		crate::commands::free_caches();
		app_data!().send();
	}
}
