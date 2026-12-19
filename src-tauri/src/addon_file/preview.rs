use std::{path::PathBuf, sync::Arc};

use super::{ExtractDestination, AddonEntry, AddonError, AddonFile};
use parking_lot::Mutex;

lazy_static! {
	static ref PREVIEW_VPK: Mutex<Option<Arc<AddonFile>>> = Mutex::new(None);
}

fn previewed(vpk_path: PathBuf) -> Result<Arc<AddonFile>, AddonError> {
	let mut lock = PREVIEW_VPK.lock();
	if let Some(vpk) = lock.as_ref().filter(|vpk| vpk.path == vpk_path) {
		return Ok(vpk.clone());
	}

	let mut vpk = AddonFile::open(vpk_path)?;
	vpk.entries()?;
	let vpk = Arc::new(vpk);
	*lock = Some(vpk.clone());
	Ok(vpk)
}

#[tauri::command]
pub fn preview_vpk(path: Option<PathBuf>) -> Result<Option<Vec<AddonEntry>>, AddonError> {
	*PREVIEW_VPK.lock() = None;

	path.map(|path| {
		let vpk = previewed(path)?;
		let mut entries: Vec<AddonEntry> = vpk.entries.as_ref().unwrap().values().cloned().collect();
		entries.sort_unstable_by(|a, b| a.path.cmp(&b.path));
		Ok(entries)
	})
	.transpose()
}

#[tauri::command]
pub fn extract_preview_entry(vpk_path: PathBuf, entry_path: String) -> Option<u32> {
	let vpk = previewed(vpk_path).ok()?;
	let transaction = transaction!();
	let id = transaction.id;

	rayon::spawn(move || {
		vpk.extract_entry(&entry_path, &transaction).ok();
	});

	Some(id)
}

#[tauri::command]
pub fn extract_preview_vpk(vpk_path: PathBuf, dest: ExtractDestination) -> Option<u32> {
	let mut vpk = (*previewed(vpk_path).ok()?).clone();
	let transaction = transaction!();
	let id = transaction.id;

	rayon::spawn(move || {
		vpk.extract(dest, &transaction, true).ok();
	});

	Some(id)
}
