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

use crate::{addon_file::Format, game, game::Game, webview::Addon, AddonFile};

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

fn paths_in(folder: &Path) -> impl Iterator<Item = PathBuf> {
	folder.read_dir().into_iter().flatten().filter_map(|entry| Some(entry.ok()?.path()))
}

pub fn addon_files(game: &Game, folder: &Path) -> impl Iterator<Item = PathBuf> {
	let format = game.format;
	paths_in(folder).filter(move |path| format.is_addon_file(path))
}

fn installed_files(game: &Game, game_dir: &Path) -> Vec<PathBuf> {
	if !game.lists_installed_addons {
		return Vec::new();
	}
	let addons = game.addons_dir(game_dir);
	let workshop: Vec<PathBuf> = match game.format {
		Format::Vpk => vec![addons.join("workshop")],
		Format::Gma | Format::Zip => game.workshop_dir(game_dir).iter().flat_map(|folder| paths_in(folder)).collect(),
	};
	workshop.iter().chain([&addons]).flat_map(|folder| addon_files(game, folder)).collect()
}

fn workshop_id(game: &Game, path: &Path) -> Option<PublishedFileId> {
	let app_id = game.app_id.0.to_string();
	let item_folder = path.parent().filter(|folder| folder.parent().and_then(Path::file_name) == Some(app_id.as_ref()));
	let name = item_folder.map_or_else(|| path.file_stem(), Path::file_name);
	name?.to_str()?.parse().ok().map(PublishedFileId)
}

#[derive(Debug)]
pub struct GameAddons {
	discovered: AtomicU8,
	paths: RwLock<HashMap<PathBuf, Arc<Addon>>>,
	pages: RwLock<Vec<Arc<Addon>>>,
}

impl GameAddons {
	pub fn init() -> GameAddons {
		GameAddons {
			discovered: AtomicU8::new(Discovered::No.into()),
			paths: RwLock::new(HashMap::new()),
			pages: RwLock::new(Vec::new()),
		}
	}

	pub fn workshop_id(path: &Path) -> Option<PublishedFileId> {
		workshop_id(game(), path)
	}

	pub fn refresh(&self) {
		self.discovered.store(Discovered::Discovering.into(), Ordering::Release);

		let Some(game_dir) = app_data!().game_dir() else {
			*self.paths.write() = HashMap::new();
			*self.pages.write() = Vec::new();
			search!().replace_installed::<Arc<Addon>>(&[]);

			self.discovered.store(Discovered::No.into(), Ordering::Release);
			return;
		};

		let vpk_paths = installed_files(game(), &game_dir);

		let (tx, rx) = mpsc::channel();
		DISCOVERY_POOL.spawn(move || {
			vpk_paths.into_par_iter().for_each_with(tx, |tx, path| {
				if let Ok(mut vpk) = AddonFile::open(&path) {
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
pub fn get_installed_addon(path: PathBuf) -> Option<Addon> {
	if !path.is_absolute() || !game().format.is_addon_file(&path) {
		return None;
	}

	let mut vpk = AddonFile::open(&path).ok()?;
	ignore! { vpk.metadata() };
	Some(Addon::Installed(vpk))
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
			let shown_id = workshop_id.or_else(|| GameAddons::workshop_id(&path));
			webview_emit!("ExtractionStarted", (transaction.id, path.clone(), file_name, shown_id));
			(transaction, path, workshop_id)
		})
		.collect();

	let mut used_names = HashSet::new();
	for (transaction, path, workshop_id) in queued {
		if transaction.aborted() {
			continue;
		}
		println!("Extracting {}", path.display());
		match AddonFile::open(&path) {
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
	use crate::{
		addon_file::tests::TestFolder,
		game::{GARRYS_MOD, LEFT_4_DEAD_2, SOURCE_FILMMAKER},
	};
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

	fn installed(game: &Game, game_folder: &str, files: &[&str]) -> Vec<(String, Option<u64>)> {
		let files: Vec<(&str, &[u8])> = files.iter().map(|file| (*file, &b"x"[..])).collect();
		let library = TestFolder::with_files(&files);
		let mut found: Vec<_> = installed_files(game, &library.join("steamapps/common").join(game_folder))
			.iter()
			.map(|path| (path.file_name().unwrap().to_string_lossy().into_owned(), workshop_id(game, path).map(|id| id.0)))
			.collect();
		found.sort();
		found
	}

	#[test]
	fn garrys_mod_addons_are_found_in_the_workshop_folder() {
		let found = installed(
			&GARRYS_MOD,
			"GarrysMod",
			&[
				"steamapps/workshop/content/4000/104691717/pac3.gma",
				"steamapps/workshop/content/4000/220336312/2016.gma",
				"steamapps/workshop/content/4000/220336312/notes.txt",
				"steamapps/workshop/content/4000/279079869/9405_legacy.bin",
				"steamapps/workshop/content/550/5/other_game.gma",
				"steamapps/common/GarrysMod/garrysmod/addons/mine.gma",
				"steamapps/common/GarrysMod/garrysmod/addons/unpacked/lua/a.lua",
			],
		);
		let expected = [("2016.gma", Some(220336312)), ("9405_legacy.bin", Some(279079869)), ("mine.gma", None), ("pac3.gma", Some(104691717))];
		assert_eq!(found, expected.map(|(name, id)| (name.to_owned(), id)));
	}

	#[test]
	fn left_4_dead_2_addons_are_found_in_the_game_folder() {
		let found = installed(
			&LEFT_4_DEAD_2,
			"Left 4 Dead 2",
			&[
				"steamapps/common/Left 4 Dead 2/left4dead2/addons/mine.vpk",
				"steamapps/common/Left 4 Dead 2/left4dead2/addons/workshop/123456.vpk",
				"steamapps/common/Left 4 Dead 2/left4dead2/addons/workshop/123456.jpg",
				"steamapps/workshop/content/4000/5/other_game.vpk",
			],
		);
		assert_eq!(found, [("123456.vpk".to_owned(), Some(123456)), ("mine.vpk".to_owned(), None)]);
	}

	#[test]
	fn source_filmmaker_has_no_list_of_installed_addons() {
		let found = installed(
			&SOURCE_FILMMAKER,
			"SourceFilmmaker",
			&["steamapps/common/SourceFilmmaker/game/mine.zip", "steamapps/workshop/content/1840/5/6_legacy.bin"],
		);
		assert_eq!(found, []);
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
