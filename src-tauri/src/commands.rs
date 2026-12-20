use std::path::PathBuf;

pub fn invoke_handler() -> impl Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync + 'static {
	let handler: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = tauri::generate_handler![
		check_dir,
		path_exists,
		open,
		open_file_location,
		crate::logging::is_saving_logs,
		crate::webview::reloaded,
		crate::webview::js_error,
		crate::webview::error,
		crate::webview::info,
		crate::webview::warn,
		crate::transactions::websocket,
		crate::transactions::cancel_transaction,
		crate::appdata::update_settings,
		crate::appdata::switch_game,
		crate::appdata::validate_game_dir,
		crate::appdata::window_resized,
		crate::change_notes::change_notes,
		crate::game_addons::browse_installed_addons,
		crate::game_addons::get_installed_addon,
		crate::game_addons::downloader_extract_vpks,
		crate::steam::is_steam_connected,
		crate::steam::get_current_user,
		crate::steam::users::get_steam_user,
		crate::steam::workshop::fetch_workshop_items,
		crate::steam::workshop::fetch_workshop_item,
		crate::steam::workshop::browse_my_workshop,
		crate::steam::workshop::workshop_item_channel,
		crate::steam::downloads::find_workshop_addons,
		crate::steam::downloads::workshop_download,
		crate::steam::publishing::check_addon,
		crate::steam::publishing::publish,
		crate::steam::publishing::verify_icon,
		crate::steam::publishing::verify_image,
		crate::steam::showcase_images::showcase_images,
		crate::addon_size_analyzer::addon_size_analyzer,
		crate::addon_file::preview::preview_vpk,
		crate::addon_file::preview::extract_preview_entry,
		crate::addon_file::preview::extract_preview_vpk,
		crate::addon_file::extract::extract_vpk,
		crate::search::search,
		crate::search::search_channel,
	];

	// This weirdness is needed because when gmpublisher was written,
	// commands were sent from another thread. This is no longer the case,
	// and there are many main-thread-not-allowed debug assertions littered
	// all over the codebase, so we invoke the commands from other threads
	// to work around this.
	let (tx, rx) = std::sync::mpsc::channel::<tauri::ipc::Invoke<tauri::Wry>>();

	let run = move |invoke: tauri::ipc::Invoke<tauri::Wry>| {
		let resolver = invoke.resolver.clone();
		let command = invoke.message.command().to_string();
		if !handler(invoke) {
			resolver.reject(format!("command {command} not found"));
		}
	};

	std::thread::spawn(move || {
		while let Ok(invoke) = rx.recv() {
			run(invoke);
		}
	});

	move |invoke| {
		if matches!(invoke.message.command(), "update_settings" | "window_resized") {
			tx.send(invoke).unwrap();
		} else {
			std::thread::spawn(move || run(invoke));
		}
		true
	}
}

pub fn free_caches() {
	crate::game_addons::free_caches();
	crate::steam::workshop::free_caches();
	search!().clear();
}

#[tauri::command]
pub fn check_dir(path: PathBuf) -> bool {
	path.is_absolute() && path.is_dir()
}

#[tauri::command]
pub fn path_exists(path: PathBuf) -> bool {
	path.exists()
}

#[tauri::command]
pub fn open(path: PathBuf) {
	crate::path::open(path);
}

#[tauri::command]
pub fn open_file_location(path: PathBuf) {
	crate::path::open_file_location(path);
}

