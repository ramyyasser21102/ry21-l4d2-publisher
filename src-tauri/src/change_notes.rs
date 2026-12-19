use std::{
	collections::HashMap,
	fs,
	io::ErrorKind,
	path::{Path, PathBuf},
	time::{SystemTime, UNIX_EPOCH},
};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use steamworks::PublishedFileId;

use crate::appdata::save_json;

const FILE_NAME: &str = "change_notes.json";
const MAX_NOTES_PER_ADDON: usize = 50;

static NOTES_FILE: Mutex<()> = parking_lot::const_mutex(());

type ChangeNotes = HashMap<PublishedFileId, Vec<ChangeNote>>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangeNote {
	date: u64,
	text: String,
}

fn now_in_seconds() -> u64 {
	SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs())
}

fn load(folder: &Path) -> Result<ChangeNotes, anyhow::Error> {
	let path = folder.join(FILE_NAME);
	let contents = match fs::read(&path) {
		Ok(contents) => contents,
		Err(error) if error.kind() == ErrorKind::NotFound => return Ok(ChangeNotes::new()),
		Err(error) => return Err(error.into()),
	};
	if let Ok(notes) = serde_json::from_slice(&contents) {
		return Ok(notes);
	}
	fs::rename(&path, folder.join(format!("change_notes.damaged-{}.json", now_in_seconds())))?;
	Ok(ChangeNotes::new())
}

fn read(folder: &Path, id: PublishedFileId) -> Result<Vec<ChangeNote>, anyhow::Error> {
	let _file = NOTES_FILE.lock();
	Ok(load(folder)?.remove(&id).unwrap_or_default())
}

fn add(folder: &Path, id: PublishedFileId, text: &str) -> Result<(), anyhow::Error> {
	let _file = NOTES_FILE.lock();
	let mut notes = load(folder)?;
	let addon_notes = notes.entry(id).or_default();
	addon_notes.insert(
		0,
		ChangeNote {
			date: now_in_seconds(),
			text: text.to_owned(),
		},
	);
	addon_notes.truncate(MAX_NOTES_PER_ADDON);
	save_json(&folder.join(FILE_NAME), &notes)
}

fn folder() -> PathBuf {
	app_data!().user_data_dir().to_path_buf()
}

pub fn remember(id: PublishedFileId, text: &str) {
	if let Err(error) = add(&folder(), id, text) {
		println!("Could not save the change note: {error}");
	}
}

#[tauri::command]
pub fn change_notes(id: PublishedFileId) -> Result<Vec<ChangeNote>, String> {
	read(&folder(), id).map_err(|error| format!("ERR_PATH_IO_ERROR:{error}"))
}

#[cfg(test)]
mod tests {
	use super::*;

	struct Folder(PathBuf);
	impl Folder {
		fn new(name: &str) -> Self {
			let path = std::env::temp_dir().join(format!("l4d2publisher_notes_{name}_{}", std::process::id()));
			fs::create_dir_all(&path).unwrap();
			Self(path)
		}
	}
	impl Drop for Folder {
		fn drop(&mut self) {
			fs::remove_dir_all(&self.0).ok();
		}
	}

	fn texts(folder: &Folder, id: u64) -> Vec<String> {
		read(&folder.0, PublishedFileId(id)).unwrap().into_iter().map(|note| note.text).collect()
	}

	#[test]
	fn notes_are_kept_per_addon_with_the_newest_first() {
		let folder = Folder::new("order");
		assert!(texts(&folder, 1).is_empty());
		add(&folder.0, PublishedFileId(1), "First").unwrap();
		add(&folder.0, PublishedFileId(2), "Other addon").unwrap();
		add(&folder.0, PublishedFileId(1), "Second").unwrap();
		assert_eq!(texts(&folder, 1), ["Second", "First"]);
		assert_eq!(texts(&folder, 2), ["Other addon"]);
		assert!(read(&folder.0, PublishedFileId(1)).unwrap()[0].date > 1_700_000_000);
	}

	#[test]
	fn only_the_newest_notes_are_kept() {
		let folder = Folder::new("limit");
		for number in 0..=MAX_NOTES_PER_ADDON {
			add(&folder.0, PublishedFileId(1), &number.to_string()).unwrap();
		}
		let texts = texts(&folder, 1);
		assert_eq!(texts.len(), MAX_NOTES_PER_ADDON);
		assert_eq!(texts[0], MAX_NOTES_PER_ADDON.to_string());
		assert_eq!(texts.last().unwrap(), "1");
	}

	#[test]
	fn a_damaged_file_is_kept_and_a_new_one_started() {
		let folder = Folder::new("damaged");
		fs::write(folder.0.join(FILE_NAME), "{ half a fi").unwrap();
		add(&folder.0, PublishedFileId(1), "New").unwrap();
		assert_eq!(texts(&folder, 1), ["New"]);

		let contents: Vec<String> = fs::read_dir(&folder.0).unwrap().map(|file| fs::read_to_string(file.unwrap().path()).unwrap()).collect();
		assert_eq!(contents.len(), 2);
		assert!(contents.iter().any(|text| text == "{ half a fi"));
	}

	#[test]
	fn a_missing_folder_is_created() {
		let folder = Folder::new("missing");
		let inner = folder.0.join("new");
		add(&inner, PublishedFileId(1), "Text").unwrap();
		assert_eq!(read(&inner, PublishedFileId(1)).unwrap().len(), 1);
	}
}
