use parking_lot::{Condvar, Mutex, MutexGuard};
use serde::Serialize;

use std::{
	collections::HashSet, fs, path::PathBuf, sync::{atomic::AtomicBool, Arc}
};

use steamworks::{AppId, ClientManager, FileType, ItemState, PublishedFileId, QueryResults, UGC};

use crate::{addon_file::gma::is_compressed_gma, game, game::Game, game_addons::addon_files, transactions::Transaction};

lazy_static! {
	pub static ref DOWNLOADS: Downloads = Downloads::init();
}

#[derive(Debug)]
pub struct DownloadInner {
	item: PublishedFileId,
	transaction: Transaction,
	sent_total: AtomicBool,
}
impl std::hash::Hash for DownloadInner {
	fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
		self.item.hash(state);
	}
}
impl Eq for DownloadInner {}
impl PartialEq for DownloadInner {
	fn eq(&self, other: &Self) -> bool {
		self.item == other.item
	}
}
impl std::ops::Deref for DownloadInner {
	type Target = PublishedFileId;
	fn deref(&self) -> &Self::Target {
		&self.item
	}
}
pub type Download = Arc<DownloadInner>;

enum QueriedItem {
	Addon(u32),
	Collection(Vec<PublishedFileId>),
}

#[derive(Debug, Serialize)]
pub struct FoundAddon {
	id: PublishedFileId,
	size: u32,
}

fn belongs_to(game: &Game, app_id: Option<AppId>) -> bool {
	app_id.map_or(true, |app_id| app_id == game.app_id)
}

fn downloaded_file(ugc: &UGC<ClientManager>, item: PublishedFileId) -> Option<PathBuf> {
	let path = PathBuf::from(ugc.item_install_info(item)?.folder);
	if path.is_file() {
		return Some(path);
	}
	addon_files(game(), &path).next()
}

fn keep_copy(steam_file: PathBuf, folder: Option<&PathBuf>, item: PublishedFileId, extension: &str) -> PathBuf {
	let Some(folder) = folder else { return steam_file };
	let copy = folder.join(format!("{}.{extension}", item.0));
	match fs::create_dir_all(folder).and_then(|_| fs::copy(&steam_file, &copy)) {
		Ok(_) => copy,
		Err(error) => {
			log!(Warn, "Could not copy {} to {}: {error}", steam_file.display(), copy.display());
			steam_file
		}
	}
}

fn ready_to_start(waiting: &mut Vec<Download>, in_progress: &[Download]) -> Vec<Download> {
	let mut ready = Vec::new();
	for download in std::mem::take(waiting) {
		if download.transaction.aborted() {
			continue;
		}
		if in_progress.contains(&download) || ready.contains(&download) {
			waiting.push(download);
		} else {
			ready.push(download);
		}
	}
	ready
}

pub struct Downloads {
	pending: Mutex<Vec<Download>>, // TODO consider using VecDeque?
	downloading: Mutex<Vec<Download>>,
	watchdog: Condvar,
}
impl Downloads {
	fn init() -> Self {
		Self {
			pending: Mutex::new(Vec::new()),
			downloading: Mutex::new(Vec::new()),
			watchdog: Condvar::new(),
		}
	}

	fn ready_to_extract(path: PathBuf, item: PublishedFileId) {
		rayon::spawn(move || {
			let extension = if is_compressed_gma(&path) { "bin" } else { game().format.extension() };
			let path = keep_copy(path, app_data!().downloads_dir().as_ref(), item, extension);
			let size = path.metadata().map(|metadata| metadata.len()).unwrap_or(0);
			webview_emit!("DownloadReady", (path, item, size));
		});
	}

	fn fail_download(item: PublishedFileId, error: &'static str) {
		let transaction = transaction!();
		webview_emit!("DownloadStarted", transaction.id);
		transaction.data((0, item));
		transaction.error(error, turbonone!());
	}

	fn push_download(ugc: &UGC<ClientManager>, pending: &mut MutexGuard<Vec<Download>>, item: PublishedFileId) {
		let state = ugc.item_state(item);
		if state.intersects(ItemState::INSTALLED) && !state.intersects(ItemState::NEEDS_UPDATE) {
			if let Some(path) = downloaded_file(ugc, item) {
				Downloads::ready_to_extract(path, item);
			} else {
				Downloads::fail_download(item, "ERR_DOWNLOAD_MISSING");
			}
		} else {
			let download = Arc::new(DownloadInner {
				item,
				sent_total: AtomicBool::new(false),
				transaction: transaction!(),
			});

			webview_emit!("DownloadStarted", download.transaction.id);
			download.transaction.data((0, item));

			pending.push(download);
		}
	}

	fn find(ids: Vec<PublishedFileId>) -> Vec<FoundAddon> {
		let mut found = Vec::new();
		let mut seen: HashSet<PublishedFileId> = ids.iter().copied().collect();
		let mut unresolved = ids;

		while !unresolved.is_empty() {
			let queried = std::mem::take(&mut unresolved);
			let Some(items) = Downloads::query(&queried) else {
				for item in queried {
					Downloads::fail_download(item, "ERR_DOWNLOAD_FAILED");
				}
				break;
			};
			for (id, item) in queried.into_iter().zip(items) {
				match item {
					Some(QueriedItem::Addon(size)) => found.push(FoundAddon { id, size }),
					Some(QueriedItem::Collection(children)) => unresolved.extend(children.into_iter().filter(|child| seen.insert(*child))),
					None => Downloads::fail_download(id, "ERR_ITEM_NOT_FOUND"),
				}
			}
		}

		steam!().fetch_workshop_items(found.iter().map(|addon| addon.id).collect());
		found
	}

	fn query(ids: &[PublishedFileId]) -> Option<Vec<Option<QueriedItem>>> {
		if !steam!().connected() {
			return None;
		}

		let response = Arc::new(Mutex::new(None));
		let response_ref = response.clone();
		steam!()
			.client()
			.ugc()
			.query_items(ids.to_vec())
			.ok()?
			.include_children(true)
			.fetch(move |results: Result<QueryResults<'_>, steamworks::SteamError>| {
				*response_ref.lock() = Some(results.ok().map(|results| {
					results
						.iter()
						.enumerate()
						.map(|(i, item)| {
							item.and_then(|item| match item.file_type {
								FileType::Collection => Some(QueriedItem::Collection(results.get_children(i as u32).unwrap_or_default())),
								_ => belongs_to(game(), item.consumer_app_id).then_some(QueriedItem::Addon(item.file_size)),
							})
						})
						.collect()
				}));
			});

		while response.lock().is_none() && steam!().connected() {
			steam!().run_callbacks();
		}
		let items = response.lock().take();
		items.flatten()
	}

	pub fn download(&self, ids: Vec<PublishedFileId>) {
		if !steam!().connected() {
			for item in ids {
				Downloads::fail_download(item, "ERR_DOWNLOAD_FAILED");
			}
			return;
		}

		let mut pending = self.pending.lock();
		let ugc = steam!().client().ugc();
		for item in ids {
			Downloads::push_download(&ugc, &mut pending, item);
		}

		if !pending.is_empty() {
			drop(pending);
			self.start();
		}
	}

	pub fn start(&self) {
		let mut downloading = self.downloading.lock();
		downloading.append(&mut self.pending.lock());

		self.watchdog.notify_one();
	}

	pub(super) fn watchdog() {
		let in_progress: Arc<Mutex<Vec<Arc<DownloadInner>>>> = Arc::new(Mutex::new(vec![]));
		let in_progress_ref = in_progress.clone();
		let _cb = steam!().register_callback(move |result: steamworks::DownloadItemResult| {
			if result.app_id == game().app_id {
				let mut in_progress = in_progress_ref.lock();
				if let Ok(pos) = in_progress.binary_search_by_key(&result.published_file_id.0, |download| download.0) {
					let download = in_progress.remove(pos);
					if let Some(error) = result.error {
						println!("ISteamUGC Download ERROR: {:?}", download.item);
						download.transaction.error("ERR_STEAM_ERROR", error);
					} else if let Some(path) = downloaded_file(&steam!().client().ugc(), download.item) {
						println!("ISteamUGC Download SUCCESS: {:?}", download.item);
						download.transaction.finished(turbonone!());
						Downloads::ready_to_extract(path, download.item);
					} else {
						println!("ISteamUGC Download MISSING: {:?}", download.item);
						download.transaction.error("ERR_DOWNLOAD_MISSING", turbonone!());
					}
				} else {
					dprintln!("ISteamUGC Download ???: {:?}", result.published_file_id);
				}
			}
		});

		let ugc = steam!().client().ugc();
		loop {
			{
				let mut waiting = DOWNLOADS.downloading.lock();
				if waiting.is_empty() && in_progress.lock().is_empty() {
					DOWNLOADS.watchdog.wait(&mut waiting);
				}

				let mut in_progress = in_progress.lock();
				for download in ready_to_start(&mut waiting, &in_progress) {
					if !ugc.download_item(download.item, true) {
						download.transaction.error("ERR_DOWNLOAD_FAILED", turbonone!());
						continue;
					} else {
						println!("Starting ISteamUGC Download for {:?}", download.item);
					}

					let pos = in_progress.partition_point(|other| other.item < download.item);
					in_progress.insert(pos, download);
				}
			}

			if let Some(mut in_progress) = in_progress.try_lock() {
				let mut i = 0;
				while i < in_progress.len() {
					let download = &in_progress[i];
					if download.transaction.aborted() {
						in_progress.remove(i);
					} else if let Some((current, total)) = ugc.item_download_info(download.item) {
						if total > 0 {
							if !download.sent_total.fetch_or(true, std::sync::atomic::Ordering::SeqCst) {
								download.transaction.data((1, total));
							}
							download.transaction.progress(current as f64 / total as f64);
						}
					}
					i += 1;
				}
			}
			steam!().run_callbacks();
		}
	}
}

#[tauri::command]
pub fn workshop_download(ids: Vec<PublishedFileId>) {
	downloads!().download(ids);
}

#[tauri::command]
pub fn find_workshop_addons(ids: Vec<PublishedFileId>) -> Vec<FoundAddon> {
	Downloads::find(ids)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::game::{GARRYS_MOD, LEFT_4_DEAD_2};

	#[test]
	fn only_items_of_the_current_game_are_downloaded() {
		assert!(belongs_to(&LEFT_4_DEAD_2, Some(AppId(550))));
		assert!(belongs_to(&GARRYS_MOD, Some(AppId(4000))));
		assert!(!belongs_to(&LEFT_4_DEAD_2, Some(AppId(4000))));
		assert!(!belongs_to(&GARRYS_MOD, Some(AppId(550))));
		assert!(belongs_to(&GARRYS_MOD, None));
	}

	#[test]
	fn a_copy_of_the_download_is_kept_in_the_downloads_folder() {
		let folder = std::env::temp_dir().join(format!("l4d2publisher_copy_{}", std::process::id()));
		let steam_file = folder.join("steam").join("123_legacy.bin");
		std::fs::create_dir_all(steam_file.parent().unwrap()).unwrap();
		std::fs::write(&steam_file, b"VPK").unwrap();
		let downloads = folder.join("Left 4 Dead 2").join("Downloads");

		let copy = keep_copy(steam_file.clone(), Some(&downloads), PublishedFileId(123), "vpk");
		let blocked = keep_copy(steam_file.clone(), Some(&steam_file), PublishedFileId(123), "vpk");
		let without_folder = keep_copy(steam_file.clone(), None, PublishedFileId(123), "vpk");
		let copied = std::fs::read(&copy);
		std::fs::remove_dir_all(&folder).unwrap();

		assert_eq!(copy, downloads.join("123.vpk"));
		assert_eq!(copied.unwrap(), b"VPK");
		assert_eq!(blocked, steam_file);
		assert_eq!(without_folder, steam_file);
	}

	fn download(id: u64) -> Download {
		Arc::new(DownloadInner {
			item: PublishedFileId(id),
			transaction: transaction!(),
			sent_total: AtomicBool::new(false),
		})
	}

	fn ids(downloads: &[Download]) -> Vec<u64> {
		downloads.iter().map(|download| download.item.0).collect()
	}

	#[test]
	fn new_downloads_start_while_others_are_running() {
		let running = vec![download(1)];
		let cancelled = download(3);
		cancelled.transaction.cancel();
		let mut waiting = vec![download(2), download(1), cancelled, download(2)];

		let ready = ready_to_start(&mut waiting, &running);

		assert_eq!(ids(&ready), [2]);
		assert_eq!(ids(&waiting), [1, 2]);
		assert_eq!(ids(&ready_to_start(&mut waiting, &[])), [1, 2]);
		assert!(waiting.is_empty());
	}
}
