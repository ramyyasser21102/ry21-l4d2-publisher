use serde::Serialize;
use std::{
	cell::RefCell,
	collections::{HashSet, VecDeque},
	ops::DerefMut,
	sync::{
		atomic::{AtomicBool, Ordering},
		Arc,
	},
};

use steamworks::{PublishedFileId, QueryResult, QueryResults, SteamError, SteamId};

use parking_lot::Mutex;

use super::{remote_storage::Visibility, users::SteamUser, Steam};

use crate::{game, webview::Addon};

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WorkshopItem {
	pub id: PublishedFileId,
	pub title: String,
	pub owner: Option<SteamUser>,
	pub time_created: u32,
	pub time_updated: u32,
	pub description: Option<String>,
	pub visibility: Option<Visibility>,
	pub score: f32,
	pub tags: Vec<String>,
	pub preview_url: Option<String>,
	pub subscriptions: u64,
	//pub search_title: String,
	#[serde(serialize_with = "super::serialize_opt_steamid", rename = "steamid64")]
	pub steamid: Option<SteamId>,

	pub dead: bool,
}
impl From<QueryResult> for WorkshopItem {
	fn from(result: QueryResult) -> Self {
		WorkshopItem {
			id: result.published_file_id,
			title: result.title.clone(),
			steamid: Some(result.owner),
			owner: None,
			time_created: result.time_created,
			time_updated: result.time_updated,
			description: Some(result.description), // TODO parse or strip bbcode?
			visibility: Some(result.visibility.into()),
			score: result.score,
			tags: result.tags,
			preview_url: None,
			subscriptions: 0,
			//search_title: result.title.to_lowercase(),
			dead: false,
		}
	}
}
impl From<PublishedFileId> for WorkshopItem {
	fn from(id: PublishedFileId) -> Self {
		WorkshopItem {
			id,
			title: id.0.to_string(),
			steamid: None,
			owner: None,
			time_created: 0,
			time_updated: 0,
			description: None,
			visibility: None,
			score: 0.,
			tags: Vec::with_capacity(0),
			preview_url: None,
			subscriptions: 0,
			//search_title: id.0.to_string(),
			dead: true,
		}
	}
}
#[derive(derive_more::Deref)]
struct FetcherBacklog(RefCell<VecDeque<PublishedFileId>>);
unsafe impl Sync for FetcherBacklog {}
lazy_static! {
	static ref FETCHER_BACKLOG: FetcherBacklog = FetcherBacklog(RefCell::new(VecDeque::new()));
	static ref FETCHER_NEXT: AtomicBool = AtomicBool::new(false);
}
fn wait_for_answer<T>(answer: &Mutex<Option<T>>, wait: impl Fn()) -> T {
	loop {
		if let Some(found) = answer.lock().take() {
			return found;
		}
		wait();
	}
}

impl Steam {
	pub fn workshop_fetcher() {
		loop {
			steam!().workshop.write(|workshop| {
				if workshop.1.is_empty() {
					FETCHER_NEXT.store(true, Ordering::Release);
					return;
				} else {
					FETCHER_NEXT.store(false, Ordering::Release);
				}

				let mut backlog = FETCHER_BACKLOG.borrow_mut();

				backlog.reserve(workshop.1.len());
				for data in std::mem::take(&mut workshop.1) {
					backlog.push_back(data);
				}

				while !backlog.is_empty() {
					let backlog_len = backlog.len();
					let mut queue = backlog.split_off((steamworks::RESULTS_PER_PAGE as usize).min(backlog_len));
					std::mem::swap(&mut queue, &mut *backlog);

					let queue: Vec<PublishedFileId> = queue.into();

					let next = Arc::new(AtomicBool::new(false));
					let next_ref = next.clone();

					steam!()
						.client()
						.ugc()
						.query_items(queue.to_owned())
						.unwrap()
						.allow_cached_response(600)
						.set_return_long_description(true)
						.fetch(move |results: Result<QueryResults<'_>, SteamError>| {
							if let Ok(results) = results {
								for (i, item) in results.iter().enumerate() {
									let item = Addon::from(if let Some(item) = item {
										let mut item: WorkshopItem = item.into();
										item.preview_url = results.preview_url(i as u32);
										item.subscriptions = results.statistic(i as u32, steamworks::UGCStatisticType::Subscriptions).unwrap_or(0);

										search!().rename_installed(item.id, &item.title);

										item
									} else {
										WorkshopItem::from(queue[i])
									});

									steam!().workshop_channel.data(item);
								}
							} else {
								std::thread::spawn(move || {
									sleep!(5);
									steam!().workshop.write(move |workshop| workshop.1.extend(queue));
								});
							}
							next_ref.store(true, Ordering::Release);
						});

					while !next.load(Ordering::Acquire) {
						steam!().run_callbacks();
					}
				}

				FETCHER_NEXT.store(true, Ordering::Release);
			});

			sleep_ms!(50);
			while !FETCHER_NEXT.load(Ordering::Acquire) {
				sleep_ms!(50);
			}
		}
	}

	pub fn fetch_workshop_items(&'static self, ids: Vec<PublishedFileId>) {
		self.workshop.write(move |workshop| {
			let (cache, queue) = workshop.deref_mut();
			queue.reserve(ids.len());
			for id in ids.into_iter().filter(|id| cache.insert(*id)) {
				queue.push(id);
			}
		});
	}

	pub fn browse_my_workshop(&'static self, page: u32) -> Option<(u32, Vec<Addon>)> {
		let results = Arc::new(Mutex::new(None));

		let results_ref = results.clone();
		let client = self.client();
		client
			.ugc()
			.query_user(
				client.steam_id.account_id(),
				steamworks::UserList::Published,
				steamworks::UGCType::ItemsReadyToUse,
				steamworks::UserListOrder::LastUpdatedDesc,
				steamworks::AppIDs::ConsumerAppId(game().app_id),
				page,
			)
			.ok()?
			.set_return_long_description(true)
			.fetch(move |result: Result<QueryResults<'_>, SteamError>| {
				if let Ok(data) = result {
					*results_ref.lock() = Some(Some((
						data.total_results(),
						data.iter()
							.enumerate()
							.filter_map(|(i, found)| {
								let mut item: WorkshopItem = found?.into();
								item.preview_url = data.preview_url(i as u32);
								item.subscriptions = data.statistic(i as u32, steamworks::UGCStatisticType::Subscriptions).unwrap_or(0);
								search!().add(&item);
								Some(item.into())
							})
							.collect::<Vec<Addon>>(),
					)));
				} else {
					*results_ref.lock() = Some(None);
				}
			});

		wait_for_answer(&results, || self.run_callbacks())
	}
}

#[tauri::command]
pub fn browse_my_workshop(page: u32) -> Option<(u32, Vec<Addon>)> {
	steam!().client_wait();
	rayon::scope(|_| steam!().browse_my_workshop(page))
}

#[tauri::command]
pub fn fetch_workshop_items(items: Vec<PublishedFileId>) {
	steam!().fetch_workshop_items(items);
}

#[tauri::command]
pub fn fetch_workshop_item(item: PublishedFileId) {
	steam!().fetch_workshop_items(vec![item]);
}

#[tauri::command]
pub fn workshop_item_channel() -> u32 {
	steam!().workshop_channel.id
}

pub fn free_caches() {
	*steam!().workshop.write_sync() = (HashSet::new(), Vec::new());
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn an_answer_is_taken_while_the_callback_still_holds_it() {
		let answer = Arc::new(Mutex::new(None));
		let held_by_callback = answer.clone();
		let found = wait_for_answer(&answer, || *held_by_callback.lock() = Some(7));
		assert_eq!(found, 7);
	}
}
