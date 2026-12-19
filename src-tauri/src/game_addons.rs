use std::{
	cmp::Reverse,
	collections::{HashMap, HashSet},
	path::{Path, PathBuf},
	sync::{
		atomic::{AtomicU8, Ordering},
		mpsc, Arc,
	},
	time::SystemTime,
};

use lazy_static::lazy_static;
use parking_lot::{MappedRwLockReadGuard, RwLock, RwLockReadGuard};
use rayon::{
	iter::{IntoParallelIterator, ParallelIterator},
	ThreadPool,
};
use serde::{ser::SerializeTuple, Deserialize};
use steamworks::PublishedFileId;

use crate::{webview::Addon, VPKFile};

lazy_static! {
	static ref DISCOVERY_POOL: ThreadPool = thread_pool!(4);
}

#[repr(u8)]
enum Discovered {
	No = 0,
	Discovering = 1,
	Yes = 2,
}
impl From<u8> for Discovered {
	#[inline(always)]
	fn from(n: u8) -> Self {
		unsafe { std::mem::transmute(n) }
	}
}
impl From<Discovered> for u8 {
	#[inline(always)]
	fn from(val: Discovered) -> Self {
		unsafe { std::mem::transmute(val) }
	}
}

#[derive(Debug)]
pub struct GameAddons {
	discovered: AtomicU8,
	paths: RwLock<HashMap<PathBuf, Arc<Addon>>>,
	pages: RwLock<Vec<Arc<Addon>>>,
	external: RwLock<HashMap<PathBuf, Option<Arc<Addon>>>>,
}

impl GameAddons {
	pub fn init() -> GameAddons {
		GameAddons {
			discovered: AtomicU8::new(Discovered::No.into()),
			paths: RwLock::new(HashMap::new()),
			pages: RwLock::new(Vec::new()),
			external: RwLock::new(HashMap::new()),
		}
	}

	fn vpk_paths(folder: &Path) -> Vec<PathBuf> {
		folder
			.read_dir()
			.into_iter()
			.flatten()
			.filter_map(|entry| Some(entry.ok()?.path()))
			.filter(|path| crate::path::has_extension(path, "vpk") && path.is_file())
			.collect()
	}

	pub fn get_ws_id<S: AsRef<str>>(file_stem: S) -> Option<PublishedFileId> {
		file_stem.as_ref().parse().ok().map(PublishedFileId)
	}

	pub fn refresh(&self) {
		self.discovered.store(Discovered::Discovering.into(), Ordering::Release);

		let Some(game) = app_data!().game_dir() else {
			*self.paths.write() = HashMap::new();
			*self.pages.write() = Vec::new();
			search!().replace_installed::<Arc<Addon>>(&[]);

			self.discovered.store(Discovered::No.into(), Ordering::Release);
			return;
		};

		let addons_dir = game.join("left4dead2/addons");
		let mut vpk_paths = GameAddons::vpk_paths(&addons_dir);
		vpk_paths.extend(GameAddons::vpk_paths(&addons_dir.join("workshop")));

		let (tx, rx) = mpsc::channel();
		DISCOVERY_POOL.spawn(move || {
			vpk_paths.into_par_iter().for_each_with(tx, |tx, path| {
				if let Ok(mut vpk) = VPKFile::open(&path) {
					match vpk.metadata() {
						Ok(_) => tx.send(vpk).unwrap(),
						Err(error) => {
							eprintln!("Skipped {}: {error}", path.display());
						}
					}
				}
			});
		});

		let ids = {
			let mut ids = Vec::new();

			let mut pages = self.pages.write();
			*pages = Vec::new();

			let mut paths = self.paths.write();
			*paths = HashMap::new();

			while let Ok(mut vpk) = rx.recv() {
				let modified = vpk
					.path
					.metadata()
					.and_then(|metadata| {
						metadata
							.modified()
							.map(|x| Some(x.duration_since(SystemTime::UNIX_EPOCH).map(|dur| dur.as_secs()).unwrap_or(0)))
					})
					.unwrap_or(None);
				vpk.modified = modified;

				if let Some(id) = vpk.id {
					ids.push(id);
				}

				let path = vpk.path.to_owned();
				let vpk: Arc<Addon> = Arc::new(vpk.into());

				pages.push(vpk.clone());
				paths.insert(path, vpk);
			}

			pages.sort_by_key(|addon| Reverse(addon.installed().modified));

			search!().replace_installed(&pages);

			println!("Discovered {} addons", paths.len());

			ids
		};

		self.discovered.store(Discovered::Yes.into(), Ordering::Release);

		browse_installed_addons(1); // Download the first page first
		steam!().fetch_workshop_items(ids); // Download the rest in the background too
	}

	pub fn discover_addons(&self) {
		main_thread_forbidden!();

		match self
			.discovered
			.compare_exchange(Discovered::No.into(), Discovered::Discovering.into(), Ordering::AcqRel, Ordering::Acquire)
		{
			Ok(_) => self.refresh(),
			Err(state) => {
				if matches!(state.into(), Discovered::Discovering) {
					while matches!(self.discovered.load(Ordering::Acquire).into(), Discovered::Discovering) {
						sleep_ms!(25);
					}
					self.discover_addons();
				}
			}
		}
	}

	pub fn from_path<P: AsRef<Path>>(&self, path: P) -> Option<Arc<Addon>> {
		self.discover_addons();
		self.paths.read().get(path.as_ref()).cloned()
	}

	pub fn get_addons(&self) -> RwLockReadGuard<'_, Vec<Arc<Addon>>> {
		self.discover_addons();
		self.pages.read()
	}
}

#[derive(Debug)]
pub struct InstalledAddonsPage(usize, MappedRwLockReadGuard<'static, [Arc<Addon>]>);
impl serde::Serialize for InstalledAddonsPage {
	fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
	where
		S: serde::Serializer,
	{
		let mut tup = serializer.serialize_tuple(2)?;
		tup.serialize_element(&self.0)?;
		tup.serialize_element(self.1.as_ref())?;
		tup.end()
	}
}

fn page_slice<T>(items: &[T], page: u32) -> &[T] {
	let start = (((page.max(1) - 1) as usize) * crate::steam::RESULTS_PER_PAGE).min(items.len());
	&items[start..(start + crate::steam::RESULTS_PER_PAGE).min(items.len())]
}

#[tauri::command]
pub fn browse_installed_addons(page: u32) -> InstalledAddonsPage {
	game_addons!().discover_addons();

	let total = game_addons!().paths.read().len();
	InstalledAddonsPage(
		total,
		RwLockReadGuard::map(game_addons!().pages.read(), |read| {
			steam!().fetch_workshop_items(
				page_slice(read, page)
					.iter()
					.filter_map(|x| x.installed().id)
					.collect(),
			);
			page_slice(read, page)
		}),
	)
}

#[tauri::command]
pub fn get_installed_addon(path: PathBuf) -> Option<Arc<Addon>> {
	game_addons!().discover_addons();

	if let Some(cached) = game_addons!().external.read().get(&path) {
		return cached.clone();
	}

	if path.is_absolute() && path.is_file() && crate::path::has_extension(&path, "vpk") {
		match VPKFile::open(&path) {
			Ok(mut vpk) => {
				ignore! { vpk.metadata() };

				let vpk = Arc::new(Addon::Installed(vpk));
				game_addons!().external.write().insert(path, Some(vpk.clone()));
				Some(vpk)
			}
			Err(_) => {
				game_addons!().external.write().insert(path, None);
				None
			}
		}
	} else {
		None
	}
}

fn unused_name(used: &mut HashSet<String>, name: &str) -> String {
	let mut unused = name.to_owned();
	let mut number = 2;
	while !used.insert(unused.clone()) {
		unused = format!("{name} ({number})");
		number += 1;
	}
	unused
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VPKToExtract {
	path: PathBuf,
	workshop_id: Option<PublishedFileId>,
}

#[tauri::command]
pub fn downloader_extract_vpks(vpks: Vec<VPKToExtract>) {
	let destination = app_data!().settings.read().extract_destination.to_owned();
	let queued: Vec<_> = vpks
		.into_iter()
		.map(|VPKToExtract { path, workshop_id }| {
			let transaction = transaction!();
			let file_name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
			let shown_id = workshop_id.or_else(|| GameAddons::get_ws_id(path.file_stem().unwrap_or_default().to_string_lossy()));
			webview_emit!("ExtractionStarted", (transaction.id, path.clone(), file_name, shown_id));
			(transaction, path, workshop_id)
		})
		.collect();

	let mut used_names = HashSet::new();
	for (transaction, path, workshop_id) in queued {
		if transaction.aborted() {
			continue;
		}
		match VPKFile::open(&path) {
			Ok(mut vpk) => {
				let title = workshop_id.and_then(|id| {
					transaction.status("reading_metadata");
					vpk.set_ws_id(id);
					vpk.metadata().ok().map(|metadata| metadata.title.to_owned())
				});
				transaction.data((title, vpk.size));
				if vpk.entries().is_ok() {
					vpk.extracted_name = unused_name(&mut used_names, &vpk.extracted_name);
				}
				vpk.extract(destination.clone(), &transaction, false).ok();
			}
			Err(error) => transaction.error(error.to_string(), turbonone!()),
		}
	}
}

pub fn free_caches() {
	let mut pages = crate::game_addons!().pages.write();
	let mut paths = crate::game_addons!().paths.write();
	*paths = HashMap::new();
	*pages = Vec::new();
	crate::game_addons!().discovered.store(Discovered::No.into(), Ordering::Release);
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::time::Duration;

	#[test]
	fn waiting_for_discovery_ends_when_discovery_does() {
		let addons = Arc::new(GameAddons::init());
		addons.discovered.store(Discovered::Discovering.into(), Ordering::Release);

		let (tx, rx) = mpsc::channel();
		let waiting = addons.clone();
		std::thread::spawn(move || {
			waiting.discover_addons();
			tx.send(()).ok();
		});

		assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
		addons.discovered.store(Discovered::Yes.into(), Ordering::Release);
		assert!(rx.recv_timeout(Duration::from_secs(5)).is_ok());
	}

	#[test]
	fn addons_with_the_same_title_get_their_own_folders() {
		let mut used = HashSet::new();
		let names = ["my_mod", "other", "my_mod", "my_mod"].map(|name| unused_name(&mut used, name));
		assert_eq!(names, ["my_mod", "other", "my_mod (2)", "my_mod (3)"]);
	}

	#[test]
	fn pages_stop_at_the_last_addon() {
		let addons: Vec<usize> = (0..70).collect();
		assert_eq!(page_slice(&addons, 1), &addons[..50]);
		assert_eq!(page_slice(&addons, 2), &addons[50..]);
		assert!(page_slice(&addons, 3).is_empty());
		assert!(page_slice(&addons[..0], 1).is_empty());
	}
}
