use parking_lot::{Condvar, Mutex, MutexGuard};
use rayon::ThreadPool;

use std::{
	collections::HashSet, path::PathBuf, sync::{atomic::AtomicBool, Arc}
};

use steamworks::{ClientManager, ItemState, PublishedFileId, QueryResults, UGC};

use crate::{
	vpk::ExtractDestination,
	transaction,
	transactions::Transaction,
	webview_emit, VPKFile, L4D2_APP_ID,
};

lazy_static! {
	pub static ref DOWNLOADS: Downloads = Downloads::init();
	static ref THREAD_POOL: ThreadPool = thread_pool!();
}

#[derive(Debug)]
pub struct DownloadInner {
	item: PublishedFileId,
	transaction: Transaction,
	sent_total: AtomicBool,
	extract_destination: ExtractDestination,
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

pub struct IDList {
	inner: Vec<PublishedFileId>,
}
impl From<IDList> for Vec<PublishedFileId> {
	fn from(val: IDList) -> Self {
		val.inner
	}
}
impl From<PublishedFileId> for IDList {
	fn from(id: PublishedFileId) -> Self {
		IDList { inner: vec![id] }
	}
}
impl From<Vec<PublishedFileId>> for IDList {
	fn from(ids: Vec<PublishedFileId>) -> Self {
		IDList { inner: ids }
	}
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

	fn extract(folder: PathBuf, item: PublishedFileId, extract_destination: ExtractDestination) {
		THREAD_POOL.spawn(move || {
			let transaction = transaction!();
			transaction.status("locating");

			webview_emit!("ExtractionStarted", (transaction.id, turbonone!(), turbonone!(), Some(item)));

			if !folder.is_file() {
				return transaction.error("ERR_DOWNLOAD_MISSING", turbonone!());
			}
			let mut vpk = match VPKFile::open(folder) {
				Ok(vpk) => vpk,
				Err(err) => return transaction.error(err.to_string(), turbonone!()),
			};
			vpk.set_ws_id(item);

			transaction.status("reading_metadata");
			let title = vpk.metadata().ok().map(|metadata| metadata.title.to_owned());
			transaction.data((title, vpk.size));

			vpk.extract(extract_destination, &transaction, false).ok();
		});
	}

	fn fail_download(item: PublishedFileId, error: &'static str) {
		let transaction = transaction!();
		webview_emit!("DownloadStarted", transaction.id);
		transaction.data((0, item));
		transaction.error(error, turbonone!());
	}

	fn push_download(
		ugc: &UGC<ClientManager>,
		pending: &mut MutexGuard<Vec<Arc<DownloadInner>>>,
		extract_destination: &Arc<ExtractDestination>,
		item: PublishedFileId,
	) {
		let state = ugc.item_state(item);
		if state.intersects(ItemState::INSTALLED) && !state.intersects(ItemState::NEEDS_UPDATE) {
			if let Some(info) = ugc.item_install_info(item) {
				Downloads::extract(PathBuf::from(info.folder), item, (**extract_destination).clone());
			} else {
				Downloads::fail_download(item, "ERR_DOWNLOAD_MISSING");
			}
		} else {
			let download = Arc::new(DownloadInner {
				item,
				sent_total: AtomicBool::new(false),
				transaction: transaction!(),
				extract_destination: (**extract_destination).clone(),
			});

			webview_emit!("DownloadStarted", download.transaction.id);
			download.transaction.data((0, item));

			pending.push(download);
		}
	}

	pub fn download<IDs: Into<IDList>>(&self, ids: IDs) {
		let mut ids: Vec<PublishedFileId> = ids.into().into();
		let extract_destination = Arc::new(app_data!().settings.read().extract_destination.to_owned());

		struct PossibleCollectionsState {
			queue: Vec<PublishedFileId>,
			downloaded: HashSet<PublishedFileId>,
		}
		impl PossibleCollectionsState {
			fn new(queue: Vec<PublishedFileId>) -> Self {
				Self {
					downloaded: HashSet::from_iter(queue.iter().copied()),
					queue,
				}
			}
		}

		let possible_collections: Arc<Mutex<PossibleCollectionsState>> = Arc::new(Mutex::new(PossibleCollectionsState::new({
			if let Some(workshop) = steam!().workshop.try_read_for(std::time::Duration::from_millis(51)) {
				let workshop_cache = &workshop.0;
				let mut possible_collections = Vec::with_capacity(ids.len());
				ids.retain(|id| {
					if workshop_cache.contains(id) {
						true
					} else {
						possible_collections.push(*id);
						false
					}
				});
				possible_collections
			} else {
				std::mem::take(&mut ids)
			}
		})));

		loop {
			let possible_collections_len;
			let possible_collections_query;
			{
				let mut possible_collections = possible_collections.lock();
				if possible_collections.queue.is_empty() || !steam!().connected() {
					break;
				}

				possible_collections_len = possible_collections.queue.len();
				possible_collections_query = core::mem::take(&mut possible_collections.queue);
			}

			let extract_destination = extract_destination.clone();
			let possible_collections = possible_collections.clone();

			let done = Arc::new(());

			let done_ref = done.clone();
			steam!()
				.client()
				.ugc()
				.query_items(possible_collections_query.clone())
				.unwrap()
				.include_children(true)
				.fetch(move |results: Result<QueryResults<'_>, steamworks::SteamError>| {
					if let Ok(results) = results {
						let mut possible_collections = possible_collections.lock();

						let mut pending = downloads!().pending.lock();
						pending.reserve(results.returned_results() as usize);

						let mut not_collections = Vec::with_capacity(possible_collections_len);

						let ugc = steam!().client().ugc();
						for (i, item) in results.iter().enumerate() {
							if let Some(item) = item {
								if item.file_type == steamworks::FileType::Collection {
									let children = results.get_children(i as u32).unwrap();
									steam!().fetch_workshop_items(children.clone());
									for item in children {
										if possible_collections.downloaded.insert(item) {
											possible_collections.queue.push(item);
										}
									}
								} else {
									not_collections.push(item.published_file_id);
									Downloads::push_download(&ugc, &mut pending, &extract_destination, item.published_file_id);
								}
							} else {
								Downloads::fail_download(possible_collections_query[i], "ERR_ITEM_NOT_FOUND");
							}
						}

						if !not_collections.is_empty() {
							steam!().fetch_workshop_items(not_collections);
						}
					} else {
						for item in possible_collections_query {
							Downloads::fail_download(item, "ERR_DOWNLOAD_FAILED");
						}
					}

					drop(done_ref);
				});

			while Arc::strong_count(&done) > 1 {
				sleep_ms!(25);
			}
		}

		for item in core::mem::take(&mut possible_collections.lock().queue) {
			Downloads::fail_download(item, "ERR_DOWNLOAD_FAILED");
		}

		let mut pending = self.pending.lock();
		if steam!().connected() {
			pending.reserve(ids.len());
			let ugc = steam!().client().ugc();
			for item in ids {
				Downloads::push_download(&ugc, &mut pending, &extract_destination, item);
			}
		} else {
			for item in ids {
				Downloads::fail_download(item, "ERR_DOWNLOAD_FAILED");
			}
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
			if result.app_id == L4D2_APP_ID {
				let mut in_progress = in_progress_ref.lock();
				if let Ok(pos) = in_progress.binary_search_by_key(&result.published_file_id.0, |download| download.0) {
					let download = in_progress.remove(pos);
					if let Some(error) = result.error {
						dprintln!("ISteamUGC Download ERROR: {:?}", download.item);
						download.transaction.error("ERR_STEAM_ERROR", error);
					} else if let Some(info) = steam!().client().ugc().item_install_info(result.published_file_id) {
						dprintln!("ISteamUGC Download SUCCESS: {:?}", download.item);
						download.transaction.finished(turbonone!());
						Downloads::extract(
							PathBuf::from(info.folder),
							download.item,
							Arc::try_unwrap(download).unwrap().extract_destination,
						);
					} else {
						dprintln!("ISteamUGC Download MISSING: {:?}", download.item);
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
						dprintln!("Starting ISteamUGC Download for {:?}", download.item);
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

#[cfg(test)]
mod tests {
	use super::*;

	fn download(id: u64) -> Download {
		Arc::new(DownloadInner {
			item: PublishedFileId(id),
			transaction: transaction!(),
			sent_total: AtomicBool::new(false),
			extract_destination: ExtractDestination::Temp,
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
