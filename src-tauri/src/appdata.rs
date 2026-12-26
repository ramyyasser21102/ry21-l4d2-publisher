use std::{
	collections::HashMap,
	fs,
	io::ErrorKind,
	path::{Path, PathBuf},
	process::Command,
	time::{SystemTime, UNIX_EPOCH},
};

use crate::{
	game,
	game::{find_game, game_arguments, Game, GAMES},
	addon_file::{ExtractDestination, ExtractionOverwriteMode},
	RwLockCow,
};

use lazy_static::lazy_static;
use parking_lot::{Mutex, RwLock, RwLockReadGuard};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use steamworks::PublishedFileId;

lazy_static! {
	static ref USER_DATA_DIR: PathBuf =
		data_folder(dirs_next::data_dir().unwrap_or_else(|| std::env::current_exe().unwrap_or_else(|_| std::env::temp_dir())));
	static ref APP_SETTINGS_PATH: PathBuf =
		dirs_next::config_dir().map_or_else(|| USER_DATA_DIR.clone(), data_folder).join("settings.json");
	static ref TEMP_DIR: PathBuf = std::env::temp_dir().join("workshop-publisher");
	static ref DOWNLOADS_DIR: Option<PathBuf> = dirs_next::download_dir();
}

const DOWNLOADS: &str = "Downloads";
const EXTRACTED: &str = "Extracted";

fn data_folder(base: PathBuf) -> PathBuf {
	let old = base.join("l4d2publisher");
	let new = base.join("workshop-publisher");
	if old.exists() && !new.exists() {
		old
	} else {
		new
	}
}

fn rename_old_folder(base: PathBuf) {
	let current = data_folder(base.clone());
	let new = base.join("workshop-publisher");
	if current != new {
		if let Err(error) = fs::rename(&current, new) {
			log!(Warn, "Could not rename the data folder {}: {error}", current.display());
		}
	}
}

pub fn rename_old_data_folders() {
	for base in [dirs_next::data_dir(), dirs_next::config_dir()].into_iter().flatten() {
		rename_old_folder(base);
	}
}

fn main_folder(chosen: Option<&PathBuf>, downloads: Option<&PathBuf>) -> Option<PathBuf> {
	chosen.filter(|folder| folder.is_absolute()).cloned().or_else(|| downloads.map(|folder| folder.join("Workshop Publisher")))
}

fn per_game_folder(main: &Path, game: &Game, kind: &str) -> PathBuf {
	main.join(game.name).join(kind)
}

fn temp_folder(chosen: Option<&PathBuf>, game: &Game) -> PathBuf {
	chosen.filter(|folder| folder.is_dir()).cloned().unwrap_or_else(|| TEMP_DIR.join(game.id))
}

fn remove_old_webview_folder(local_data: &Path) {
	let old = local_data.join("com.ry21.l4d2publisher");
	if old.is_dir() {
		match fs::remove_dir_all(&old) {
			Ok(()) => println!("Removed the old WebView folder {}", old.display()),
			Err(error) => log!(Warn, "Could not remove the old WebView folder {}: {error}", old.display()),
		}
	}
}

pub fn remove_old_webview_data() {
	if let Some(local_data) = dirs_next::data_local_dir() {
		remove_old_webview_folder(&local_data);
	}
}

pub fn now_in_seconds() -> u64 {
	SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs())
}

pub fn save_json(path: &Path, value: &impl Serialize) -> Result<(), anyhow::Error> {
	if let Some(parent) = path.parent() {
		fs::create_dir_all(parent)?;
	}

	static SAVING: Mutex<()> = parking_lot::const_mutex(());
	let _saving = SAVING.lock();
	let temporary = path.with_extension("json.tmp");
	fs::write(&temporary, serde_json::to_vec(value)?)?;
	Ok(fs::rename(temporary, path)?)
}

pub fn load_json<T: DeserializeOwned + Default>(path: &Path) -> Result<T, anyhow::Error> {
	let contents = match fs::read(path) {
		Ok(contents) => contents,
		Err(error) if error.kind() == ErrorKind::NotFound => return Ok(T::default()),
		Err(error) => return Err(error.into()),
	};
	if let Ok(value) = serde_json::from_slice(&contents) {
		return Ok(value);
	}
	fs::rename(path, path.with_extension(format!("damaged-{}.json", now_in_seconds())))?;
	Ok(T::default())
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
	pub temp: Option<PathBuf>,
	#[serde(rename = "game", skip_serializing)]
	old_game_folder: Option<PathBuf>,
	pub game_folders: HashMap<String, PathBuf>,
	pub last_game: Option<String>,
	pub user_data: Option<PathBuf>,
	pub downloads: Option<PathBuf>,

	pub sounds: bool,

	pub window_size: (f64, f64),
	pub window_maximized: bool,

	pub extract_destination: ExtractDestination,
	pub create_folder_on_extract: bool,

	pub ignore_globs: Vec<String>,

	pub my_workshop_local_paths: HashMap<PublishedFileId, PathBuf>,
	pub upscale_addon_icon: bool,

	pub language: Option<String>,

	pub extract_overwrite_mode: ExtractionOverwriteMode,

	pub color_blind: bool,
	pub reduce_motion: bool,

	pub save_logs: bool,
	pub logs: Option<PathBuf>,

	pub accepted_policy_version: Option<u32>,
}
impl Default for Settings {
	fn default() -> Self {
		Self {
			temp: None,
			old_game_folder: None,
			game_folders: HashMap::new(),
			last_game: None,
			user_data: None,
			downloads: None,

			extract_destination: ExtractDestination::default(),
			sounds: true,

			window_size: (800., 600.),
			window_maximized: false,

			create_folder_on_extract: true,

			ignore_globs: Vec::new(),
			my_workshop_local_paths: HashMap::new(),
			upscale_addon_icon: true,

			language: None,

			extract_overwrite_mode: ExtractionOverwriteMode::default(),

			color_blind: false,
			reduce_motion: false,

			save_logs: false,
			logs: None,

			accepted_policy_version: None,
		}
	}
}
impl Settings {
	pub fn init() -> Settings {
		println!("Initializing Settings...");
		let mut settings: Settings = load_json(&APP_SETTINGS_PATH).unwrap_or_default();
		settings.move_old_game_folder();
		settings
	}

	fn move_old_game_folder(&mut self) {
		if let Some(folder) = self.old_game_folder.take() {
			self.game_folders.entry(GAMES[0].id.to_owned()).or_insert(folder);
		}
	}

	pub fn game_folder(&self) -> Option<&PathBuf> {
		self.game_folders.get(game().id)
	}

	pub fn logs_folder(&self) -> Option<PathBuf> {
		self.logs.clone().filter(|folder| self.save_logs && folder.is_absolute())
	}

	pub fn save(&self) -> Result<(), anyhow::Error> {
		self.save_to(&APP_SETTINGS_PATH)
	}

	fn save_to(&self, path: &Path) -> Result<(), anyhow::Error> {
		save_json(path, self)
	}

	fn keep_window(&mut self, current: &Settings) {
		self.window_size = current.window_size;
		self.window_maximized = current.window_maximized;
	}

	pub fn sanitize(&mut self) {
		self.my_workshop_local_paths.retain(|_, path| path.is_absolute());

	}
}

#[derive(Debug, Serialize)]
pub struct AppData {
	pub settings: RwLock<Settings>,
	pub version: &'static str,
	#[serde(serialize_with = "serde_game")]
	game: (),
	games: [&'static Game; GAMES.len()],

	#[serde(serialize_with = "serde_temp_dir")]
	temp_dir: PathBuf,
	#[serde(serialize_with = "serde_game_dir")]
	game_dir: Option<PathBuf>,
	#[serde(serialize_with = "serde_user_data_dir")]
	user_data_dir: PathBuf,
	#[serde(serialize_with = "serde_main_dir")]
	main_dir: Option<PathBuf>,
	#[serde(serialize_with = "serde_extracted_dir")]
	extracted_dir: Option<PathBuf>,
}
impl AppData {
	pub fn init() -> Self {
		let settings = Settings::init();
		Self {
			settings: RwLock::new(settings),
			version: env!("CARGO_PKG_VERSION"),
			games: GAMES,

			// Placeholders
			game: (),
			temp_dir: PathBuf::new(),
			user_data_dir: PathBuf::new(),
			game_dir: None,
			main_dir: None,
			extracted_dir: None,
		}
	}

	pub fn send(&'static self) {
		webview_emit!("UpdateAppData", self);
	}

	pub fn game_dir(&self) -> Option<PathBuf> {
		println!("Locating {}...", game().name);

		if let Some(folder) = self.settings.read().game_folder().filter(|folder| folder.is_dir()) {
			println!("Using user-defined path");
			return Some(folder.to_owned());
		}

		if !steam!().connected() {
			println!("Steam is not connected, parsing Steam library folders...");
			match steamlocate::SteamDir::locate().and_then(|mut steam_dir| steam_dir.app(&game().app_id.0).map(|steam_app| steam_app.path.to_owned())) {
				Some(path) => {
					println!("Located!");
					return Some(path);
				}
				None => {
					println!("Failed to parse Steam library folders. Waiting for Steam...");
					for i in 0..3_u8 {
						sleep!(1);
						if steam!().connected() {
							println!("Steam connected!");
							break;
						} else if i == 2 {
							println!("Gave up.");
							return None;
						}
					}
				}
			}
		}

		println!("Getting {} location from Steamworks...", game().name);
		let game_dir: PathBuf = steam!().client().apps().app_install_dir(game().app_id).into();
		if game_dir.is_dir() {
			println!("Located!");
			Some(game_dir)
		} else {
			println!("Failed.");
			None
		}
	}

	pub fn temp_dir(&self) -> PathBuf {
		temp_folder(self.settings.read().temp.as_ref(), game())
	}

	pub fn user_data_dir(&self) -> RwLockCow<'_, PathBuf> {
		let lock = self.settings.read();
		if let Some(ref user_data) = lock.user_data {
			if user_data.is_dir() {
				return RwLockCow::Locked(RwLockReadGuard::map(lock, |s| s.user_data.as_ref().unwrap()));
			}
		}

		RwLockCow::Borrowed(&*USER_DATA_DIR)
	}

	pub fn main_dir(&self) -> Option<PathBuf> {
		main_folder(self.settings.read().downloads.as_ref(), DOWNLOADS_DIR.as_ref())
	}

	pub fn downloads_dir(&self) -> Option<PathBuf> {
		self.main_dir().map(|main| per_game_folder(&main, game(), DOWNLOADS))
	}

	pub fn extracted_dir(&self) -> Option<PathBuf> {
		self.main_dir().map(|main| per_game_folder(&main, game(), EXTRACTED))
	}
}

#[cfg(target_os = "windows")]
const PATH_SEPARATOR: char = '\\';
#[cfg(not(target_os = "windows"))]
const PATH_SEPARATOR: char = '/';

pub struct Plugin;
impl<R: tauri::Runtime> tauri::plugin::Plugin<R> for Plugin {
	fn initialization_script(&self) -> Option<String> {
		let mut sanitized = app_data!().settings.read().clone();
		sanitized.sanitize();
		*app_data!().settings.write() = sanitized;

		let mut default_ignore: Vec<String> = crate::addon_file::ignore::DEFAULT_IGNORE.iter().map(|x| x.to_string()).collect();
		default_ignore.sort();

		Some(
			include_str!("../../app/plugins/AppData.js")
				.replacen(
					"{$_APP_DATA_$}",
					&crate::escape_single_quoted_json(serde_json::ser::to_string(&*crate::APP_DATA).unwrap()),
					1,
				)
				.replacen(
					"{$_WS_DEAD_$}",
					&crate::escape_single_quoted_json(
						serde_json::ser::to_string(&crate::WorkshopItem::from(steamworks::PublishedFileId(0))).unwrap(),
					),
					1,
				)
				.replacen(
					"{$_DEFAULT_IGNORE_GLOBS_$}",
					&crate::escape_single_quoted_json(serde_json::ser::to_string(&default_ignore).unwrap()),
					1,
				)
				.replacen("{$_PATH_SEPARATOR_$}", &serde_json::ser::to_string(&PATH_SEPARATOR).unwrap(), 1),
		)
	}

	fn name(&self) -> &'static str {
		"AppData"
	}
}

#[tauri::command]
pub fn update_settings(mut settings: Settings) -> bool {
	settings.sanitize();

	let rediscover_addons = {
		let mut current = app_data!().settings.write();
		settings.keep_window(&current);
		let game_changed = current.game_folder() != settings.game_folder();
		*current = settings;
		game_changed
	};

	ignore! { app_data!().settings.read().save() };
	let logs_folder = app_data!().settings.read().logs_folder();
	crate::LOG.lock().save_to(logs_folder);

	if rediscover_addons {
		game_addons!().refresh();
		webview_emit!("InstalledAddonsRefreshed");
	}

	webview_emit!("UpdateAppData", &*crate::APP_DATA);

	true
}

#[tauri::command]
pub fn switch_game(app: tauri::AppHandle, id: String) -> Result<(), String> {
	let game = find_game(&id).ok_or("ERR_UNKNOWN")?;
	app_data!().settings.write().last_game = Some(id);
	ignore! { app_data!().settings.read().save() };

	std::env::current_exe()
		.and_then(|exe| Command::new(exe).args(game_arguments(game)).spawn())
		.map_err(|error| format!("ERR_IO_ERROR:{error}"))?;
	app.exit(0);
	Ok(())
}

#[tauri::command]
pub fn validate_game_dir(path: PathBuf) -> bool {
	path.is_absolute() && game().addons_dir(&path).is_dir()
}

#[tauri::command]
pub fn window_resized(window: tauri::WebviewWindow, width: f64, height: f64) {
	{
		let mut settings = app_data!().settings.write();

		settings.window_size = window
			.outer_size()
			.and_then(|size| Ok(size.to_logical(window.scale_factor()?)))
			.map(|size| (size.width, size.height))
			.unwrap_or((width, height));

		settings.window_maximized = webview!().window().is_maximized().unwrap_or(false);
	}
	ignore! { app_data!().settings.read().save() };
}

fn serde_game<S>(_: &(), serializer: S) -> Result<S::Ok, S::Error>
where
	S: serde::Serializer,
{
	game().serialize(serializer)
}

fn serde_game_dir<S>(_: &Option<PathBuf>, serializer: S) -> Result<S::Ok, S::Error>
where
	S: serde::Serializer,
{
	app_data!().game_dir().serialize(serializer)
}

fn serde_temp_dir<S>(_: &PathBuf, serializer: S) -> Result<S::Ok, S::Error>
where
	S: serde::Serializer,
{
	app_data!().temp_dir().serialize(serializer)
}

fn serde_user_data_dir<S>(_: &PathBuf, serializer: S) -> Result<S::Ok, S::Error>
where
	S: serde::Serializer,
{
	app_data!().user_data_dir().serialize(serializer)
}

fn serde_main_dir<S>(_: &Option<PathBuf>, serializer: S) -> Result<S::Ok, S::Error>
where
	S: serde::Serializer,
{
	app_data!().main_dir().serialize(serializer)
}

fn serde_extracted_dir<S>(_: &Option<PathBuf>, serializer: S) -> Result<S::Ok, S::Error>
where
	S: serde::Serializer,
{
	app_data!().extracted_dir().serialize(serializer)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::game::{GARRYS_MOD, LEFT_4_DEAD_2};
	use std::{fs::File, io::Read};

	#[test]
	fn saving_never_leaves_a_half_written_file() {
		let folder = std::env::temp_dir().join(format!("l4d2publisher_settings_{}", std::process::id()));
		let path = folder.join("settings.json");
		let mut settings = Settings { language: Some("en".into()), ..Default::default() };
		settings.save_to(&path).unwrap();

		let mut reader = File::open(&path).unwrap();
		settings.language = Some("ar".into());
		settings.save_to(&path).unwrap();

		let mut seen_by_reader = String::new();
		reader.read_to_string(&mut seen_by_reader).unwrap();
		drop(reader);
		let saved: Settings = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
		let files = folder.read_dir().unwrap().count();
		fs::remove_dir_all(&folder).unwrap();

		assert!(seen_by_reader.contains(r#""language":"en""#));
		assert_eq!(saved.language.as_deref(), Some("ar"));
		assert_eq!(files, 1);
	}

	#[test]
	fn damaged_settings_are_kept_beside_the_new_ones() {
		let folder = std::env::temp_dir().join(format!("l4d2publisher_damaged_settings_{}", std::process::id()));
		let path = folder.join("settings.json");
		fs::create_dir_all(&folder).unwrap();
		fs::write(&path, r#"{"language":"ar","temp":"C:\\half"#).unwrap();

		let settings: Settings = load_json(&path).unwrap();
		settings.save_to(&path).unwrap();
		let contents: Vec<String> = folder.read_dir().unwrap().map(|file| fs::read_to_string(file.unwrap().path()).unwrap()).collect();
		fs::remove_dir_all(&folder).unwrap();

		assert_eq!(settings.language, None);
		assert_eq!(contents.len(), 2);
		assert!(contents.iter().any(|text| text.starts_with(r#"{"language":"ar""#)));
	}

	#[test]
	fn settings_from_the_window_do_not_undo_a_resize() {
		let current = Settings { window_size: (1200., 900.), window_maximized: true, ..Default::default() };
		let mut settings = Settings { sounds: false, ..Default::default() };
		settings.keep_window(&current);
		assert_eq!(settings.window_size, (1200., 900.));
		assert!(settings.window_maximized);
		assert!(!settings.sounds);
	}

	#[test]
	fn the_game_folder_of_version_1_belongs_to_left_4_dead_2() {
		let mut settings: Settings = serde_json::from_str(r#"{"game":"C:\\L4D2"}"#).unwrap();
		settings.move_old_game_folder();
		let expected = HashMap::from([("left4dead2".to_owned(), PathBuf::from("C:\\L4D2"))]);
		assert_eq!(settings.game_folders, expected);

		let mut saved: Settings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
		saved.move_old_game_folder();
		assert_eq!(saved.game_folders, expected);
	}

	#[test]
	fn only_an_accepted_policy_version_is_remembered() {
		let mut settings: Settings = serde_json::from_str(r#"{"language":"ar"}"#).unwrap();
		assert_eq!(settings.accepted_policy_version, None);

		settings.accepted_policy_version = Some(1);
		let saved: Settings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
		assert_eq!(saved.accepted_policy_version, Some(1));
	}

	#[test]
	fn settings_saved_with_custom_colors_still_load() {
		let saved = r#"{"sounds":false,"color_neutral":1,"color_error":2,"color_success":3}"#;
		let settings: Settings = serde_json::from_str(saved).unwrap();
		assert!(!settings.sounds);
		assert!(!settings.color_blind);
		assert!(!settings.reduce_motion);
		assert!(!serde_json::to_string(&settings).unwrap().contains("color_neutral"));
	}

	#[test]
	fn a_missing_drive_does_not_change_the_extract_destination() {
		let missing = std::env::temp_dir().join("l4d2publisher_missing_folder");
		let mut settings = Settings { extract_destination: ExtractDestination::NamedDirectory(missing.clone()), ..Default::default() };
		settings.sanitize();
		assert!(matches!(settings.extract_destination, ExtractDestination::NamedDirectory(path) if path == missing));
	}

	#[test]
	fn logs_need_the_switch_and_a_folder() {
		let folder = std::env::temp_dir();
		let with = |save_logs, logs| Settings { save_logs, logs, ..Default::default() }.logs_folder();
		assert_eq!(with(true, Some(folder.clone())), Some(folder.clone()));
		assert_eq!(with(false, Some(folder)), None);
		assert_eq!(with(true, None), None);
		assert_eq!(with(true, Some("logs".into())), None);
		assert!(!Settings::default().save_logs);
	}

	#[test]
	fn the_webview_folder_of_the_old_identifier_is_removed() {
		let local = std::env::temp_dir().join(format!("l4d2publisher_local_{}", std::process::id()));
		let old = local.join("com.ry21.l4d2publisher").join("EBWebView");
		let other = local.join("com.ry21.workshop-publisher").join("EBWebView");
		fs::create_dir_all(&old).unwrap();
		fs::create_dir_all(&other).unwrap();
		fs::write(old.join("cache"), b"old").unwrap();

		remove_old_webview_folder(&local);
		remove_old_webview_folder(&local);
		let left: Vec<_> = local.read_dir().unwrap().map(|entry| entry.unwrap().file_name()).collect();
		fs::remove_dir_all(&local).unwrap();

		assert_eq!(left, ["com.ry21.workshop-publisher"]);
	}

	fn base_folder_with_old_settings(name: &str) -> PathBuf {
		let base = std::env::temp_dir().join(format!("l4d2publisher_{name}_{}", std::process::id()));
		fs::create_dir_all(base.join("l4d2publisher")).unwrap();
		fs::write(base.join("l4d2publisher").join("settings.json"), "old").unwrap();
		base
	}

	#[test]
	fn the_old_data_folder_is_renamed_with_its_files() {
		let base = base_folder_with_old_settings("rename");
		let before = data_folder(base.clone());
		rename_old_folder(base.clone());
		rename_old_folder(base.clone());
		let after = data_folder(base.clone());
		let settings = fs::read_to_string(base.join("workshop-publisher").join("settings.json"));
		let is_old_left = base.join("l4d2publisher").exists();
		fs::remove_dir_all(&base).unwrap();

		assert_eq!(before, base.join("l4d2publisher"));
		assert_eq!(after, base.join("workshop-publisher"));
		assert_eq!(settings.unwrap(), "old");
		assert!(!is_old_left);
	}

	#[test]
	fn an_existing_data_folder_is_never_replaced_by_the_old_one() {
		let base = base_folder_with_old_settings("both");
		let new = base.join("workshop-publisher");
		fs::create_dir_all(&new).unwrap();
		fs::write(new.join("settings.json"), "new").unwrap();

		rename_old_folder(base.clone());
		let folder = data_folder(base.clone());
		let read = |name: &str| fs::read_to_string(base.join(name).join("settings.json")).unwrap();
		let contents = [read("workshop-publisher"), read("l4d2publisher")];
		fs::remove_dir_all(&base).unwrap();

		assert_eq!(folder, new);
		assert_eq!(contents, ["new", "old"]);
	}

	#[test]
	#[cfg(target_os = "windows")]
	fn a_data_folder_in_use_keeps_its_old_name_until_it_can_be_renamed() {
		let base = base_folder_with_old_settings("in_use");
		let in_use = File::open(base.join("l4d2publisher").join("settings.json")).unwrap();
		rename_old_folder(base.clone());
		let while_in_use = data_folder(base.clone());
		drop(in_use);
		rename_old_folder(base.clone());
		let afterwards = data_folder(base.clone());
		fs::remove_dir_all(&base).unwrap();

		assert_eq!(while_in_use, base.join("l4d2publisher"));
		assert_eq!(afterwards, base.join("workshop-publisher"));
	}

	#[test]
	fn a_new_install_uses_the_new_data_folder() {
		let base = std::env::temp_dir().join("l4d2publisher_missing_folder");
		assert_eq!(data_folder(base.clone()), base.join("workshop-publisher"));
	}

	#[test]
	fn each_game_gets_its_own_folders_inside_the_main_folder() {
		let main = PathBuf::from("C:\\Main");
		assert_eq!(per_game_folder(&main, &LEFT_4_DEAD_2, DOWNLOADS), PathBuf::from("C:\\Main\\Left 4 Dead 2\\Downloads"));
		assert_eq!(per_game_folder(&main, &GARRYS_MOD, EXTRACTED), PathBuf::from("C:\\Main\\Garry's Mod\\Extracted"));
	}

	#[test]
	fn the_main_folder_is_in_downloads_unless_another_is_chosen() {
		let downloads = PathBuf::from("C:\\Users\\Me\\Downloads");
		let chosen = PathBuf::from("D:\\Mods");
		assert_eq!(main_folder(None, Some(&downloads)), Some(downloads.join("Workshop Publisher")));
		assert_eq!(main_folder(Some(&chosen), Some(&downloads)), Some(chosen.clone()));
		assert_eq!(main_folder(Some(&chosen), None), Some(chosen));
		assert_eq!(main_folder(Some(&"relative".into()), Some(&downloads)), Some(downloads.join("Workshop Publisher")));
		assert_eq!(main_folder(None, None), None);
	}

	#[test]
	fn work_files_go_to_a_temporary_folder_for_each_game() {
		let base = std::env::temp_dir().join("workshop-publisher");
		assert_eq!(temp_folder(None, &LEFT_4_DEAD_2), base.join("left4dead2"));
		assert_eq!(temp_folder(None, &GARRYS_MOD), base.join("garrysmod"));
		assert_eq!(temp_folder(Some(&"Z:\\missing".into()), &GARRYS_MOD), base.join("garrysmod"));
		let chosen = std::env::temp_dir();
		assert_eq!(temp_folder(Some(&chosen), &GARRYS_MOD), chosen);
	}

	#[test]
	fn old_temporary_and_downloads_choices_move_to_the_extracted_folder() {
		for old in ["Temp", "Downloads"] {
			let settings: Settings = serde_json::from_str(&format!(r#"{{"extract_destination":"{old}","language":"ar"}}"#)).unwrap();
			assert!(matches!(settings.extract_destination, ExtractDestination::Extracted));
			assert_eq!(settings.language.as_deref(), Some("ar"));
		}
		assert!(matches!(Settings::default().extract_destination, ExtractDestination::Extracted));
	}

	#[test]
	fn a_game_that_is_not_found_does_not_change_the_extract_destination() {
		let mut settings = Settings { extract_destination: ExtractDestination::Addons, ..Default::default() };
		settings.sanitize();
		assert!(matches!(settings.extract_destination, ExtractDestination::Addons));
	}

	#[test]
	fn a_missing_drive_does_not_forget_the_addon_folders() {
		let missing = std::env::temp_dir().join("l4d2publisher_missing_folder");
		let mut settings = Settings::default();
		settings.my_workshop_local_paths.insert(PublishedFileId(1), missing.clone());
		settings.my_workshop_local_paths.insert(PublishedFileId(2), "not/absolute".into());
		settings.sanitize();
		assert_eq!(settings.my_workshop_local_paths, HashMap::from([(PublishedFileId(1), missing)]));
	}
}
