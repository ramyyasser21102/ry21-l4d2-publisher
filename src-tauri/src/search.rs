use std::{collections::HashMap, path::PathBuf, sync::Arc};

use parking_lot::RwLock;
use serde::{ser::SerializeTuple, Serialize};
use steamworks::PublishedFileId;

use fuzzy_matcher::{skim::SkimMatcherV2, FuzzyMatcher};

use crate::{AddonFile, Transaction, WorkshopItem};

const MAX_QUICK_RESULTS: usize = 10;

#[derive(Clone, Serialize, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
#[serde(tag = "source", content = "association")]
pub enum SearchItemSource {
	InstalledAddons(PathBuf, Option<PublishedFileId>),
	MyWorkshop(PublishedFileId),
}

#[derive(Clone, Debug)]
pub struct SearchItem {
	label: String,
	terms: Vec<String>,
	timestamp: u64,
	source: SearchItemSource,
}
impl SearchItem {
	pub fn new<D: Into<u64>>(source: SearchItemSource, label: String, terms: Vec<String>, timestamp: D) -> SearchItem {
		SearchItem {
			label,
			terms,
			timestamp: timestamp.into(),
			source,
		}
	}
}
impl Serialize for SearchItem {
	fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
	where
		S: serde::Serializer,
	{
		let mut tup = serializer.serialize_tuple(2)?;
		tup.serialize_element(&self.label)?;
		tup.serialize_element(&self.source)?;
		tup.end()
	}
}

pub trait Searchable {
	fn search_item(&self) -> Option<SearchItem>;
}
impl Searchable for WorkshopItem {
	fn search_item(&self) -> Option<SearchItem> {
		let mut terms = self.tags.clone();

		terms.push(self.id.0.to_string());

		if let Some(steamid) = &self.steamid {
			terms.push(steamid.raw().to_string());
			terms.push(steamid.steamid32());
		}

		Some(SearchItem::new(
			SearchItemSource::MyWorkshop(self.id),
			self.title.to_owned(),
			terms,
			self.time_updated,
		))
	}
}
impl Searchable for AddonFile {
	fn search_item(&self) -> Option<SearchItem> {
		let (label, mut terms): (_, Vec<String>) = match &self.metadata {
			Some(metadata) => (metadata.title.to_owned(), metadata.addon_type.iter().cloned().collect()),
			None => (self.extracted_name.to_owned(), vec![]),
		};

		if let Some(id) = self.id {
			terms.push(id.0.to_string());
		}

		Some(SearchItem::new(
			SearchItemSource::InstalledAddons(
				dunce::canonicalize(&self.path).unwrap_or_else(|_| self.path.to_owned()),
				self.id.to_owned(),
			),
			label,
			terms,
			self.modified.unwrap_or(0),
		))
	}
}
impl Searchable for std::sync::Arc<crate::webview::Addon> {
	fn search_item(&self) -> Option<SearchItem> {
		match &**self {
			crate::webview::Addon::Installed(installed) => installed.search_item(),
			crate::webview::Addon::Workshop(workshop) => workshop.search_item(),
		}
	}
}

pub struct Search {
	channel: Transaction,
	items: RwLock<HashMap<SearchItemSource, Arc<SearchItem>>>,
	matcher: SkimMatcherV2,
}
impl Search {
	pub fn init() -> Search {
		Self {
			channel: transaction!(),
			items: RwLock::new(HashMap::new()),
			matcher: SkimMatcherV2::default().ignore_case().use_cache(true),
		}
	}

	pub fn add<V: Searchable>(&self, item: &V) {
		if let Some(item) = item.search_item() {
			self.items.write().insert(item.source.clone(), Arc::new(item));
		}
	}

	pub fn replace_installed<V: Searchable>(&self, addons: &[V]) {
		let mut items = self.items.write();
		let (mut previous, others): (HashMap<_, _>, HashMap<_, _>) = std::mem::take(&mut *items)
			.into_iter()
			.partition(|(source, _)| matches!(source, SearchItemSource::InstalledAddons(..)));
		*items = others;
		for item in addons.iter().filter_map(Searchable::search_item) {
			let unchanged = previous.remove(&item.source).filter(|previous| previous.timestamp == item.timestamp);
			items.insert(item.source.clone(), unchanged.unwrap_or_else(|| Arc::new(item)));
		}
	}

	pub fn rename_installed(&self, id: PublishedFileId, title: &str) {
		for item in self.items.write().values_mut() {
			if matches!(item.source, SearchItemSource::InstalledAddons(_, Some(installed)) if installed == id) && item.label != title {
				let item = Arc::make_mut(item);
				let old_label = std::mem::replace(&mut item.label, title.to_owned());
				item.terms.push(old_label);
			}
		}
	}

	pub fn quick(&self, query: &str) -> (Vec<Arc<SearchItem>>, bool) {
		let exact_title = query.to_lowercase();
		let mut matches: Vec<((bool, i64), Arc<SearchItem>)> = self
			.items
			.read()
			.values()
			.filter_map(|item| {
				let score = std::iter::once(&item.label)
					.chain(&item.terms)
					.filter_map(|text| self.matcher.fuzzy_match(text, query))
					.max()?;
				Some(((item.label.to_lowercase() == exact_title, score), item.clone()))
			})
			.collect();

		matches.sort_unstable_by(|(a_rank, a), (b_rank, b)| {
			b_rank
				.cmp(a_rank)
				.then(b.timestamp.cmp(&a.timestamp))
				.then_with(|| a.label.cmp(&b.label))
		});

		let has_more = matches.len() > MAX_QUICK_RESULTS;
		matches.truncate(MAX_QUICK_RESULTS);
		(matches.into_iter().map(|(_, item)| item).collect(), has_more)
	}

	pub fn clear(&self) {
		self.items.write().clear();
	}
}

#[tauri::command]
pub fn search(salt: u32, query: String) {
	game_addons!().discover_addons();
	search!().channel.data((salt, search!().quick(&query)));
}

#[tauri::command]
pub fn search_channel() -> u32 {
	search!().channel.id
}

#[cfg(test)]
mod tests {
	use super::*;

	impl Searchable for SearchItem {
		fn search_item(&self) -> Option<SearchItem> {
			Some(self.clone())
		}
	}

	fn empty_search() -> Search {
		let search = Search::init();
		search.channel.cancel();
		search
	}

	fn installed(id: u64, title: &str, modified: u64) -> SearchItem {
		let source = SearchItemSource::InstalledAddons(PathBuf::from(format!("{id}.vpk")), Some(PublishedFileId(id)));
		SearchItem::new(source, title.to_owned(), vec![], modified)
	}

	fn titles(search: &Search, query: &str) -> Vec<String> {
		search.quick(query).0.iter().map(|item| item.label.clone()).collect()
	}

	#[test]
	fn the_exact_title_wins_among_many_partial_matches() {
		let search = empty_search();
		for id in 1..=50 {
			search.add(&installed(id, &format!("Dark Carnival skin {id}"), 100 + id));
		}
		search.add(&installed(99, "Dark Carnival", 1));
		let (results, has_more) = search.quick("dark carnival");
		assert_eq!(results.len(), MAX_QUICK_RESULTS);
		assert!(has_more);
		assert_eq!(results[0].label, "Dark Carnival");
		assert_eq!(results[1].label, "Dark Carnival skin 50");
	}

	#[test]
	fn the_same_addon_is_found_once() {
		let search = empty_search();
		search.add(&installed(1, "Tank", 1));
		search.add(&installed(1, "Tank", 2));
		assert_eq!(titles(&search, "tank"), ["Tank"]);
		assert!(!search.quick("tank").1);
	}

	#[test]
	fn a_renamed_addon_is_found_by_both_titles_even_after_a_refresh() {
		let search = empty_search();
		let addon = installed(1, "Witch", 1);
		search.add(&addon);
		search.rename_installed(PublishedFileId(1), "Jockey");
		search.replace_installed(&[addon]);
		assert_eq!(titles(&search, "witch"), ["Jockey"]);
		assert_eq!(titles(&search, "jockey"), ["Jockey"]);
	}

	#[test]
	fn a_refresh_drops_only_the_removed_installed_addons() {
		let search = empty_search();
		search.add(&installed(1, "Smoker", 1));
		search.add(&SearchItem::new(SearchItemSource::MyWorkshop(PublishedFileId(1)), "Smoker mine".to_owned(), vec![], 1u64));
		search.replace_installed(&[installed(2, "Boomer", 1)]);
		assert_eq!(titles(&search, "smoker"), ["Smoker mine"]);
		assert_eq!(titles(&search, "boomer"), ["Boomer"]);
	}
}
