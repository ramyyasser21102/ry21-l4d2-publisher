use std::{cmp::Reverse, sync::Arc};

use indexmap::IndexMap;
use lazy_static::lazy_static;
use rayon::ThreadPool;
use steamworks::PublishedFileId;


use crate::{transactions::Transaction, webview::Addon};

lazy_static! {
	static ref THREAD_POOL: ThreadPool = thread_pool!(4);
	static ref ANALYZER_THREAD_POOL: ThreadPool = thread_pool!();
}

// https://www.win.tue.nl/~vanwijk/stm.pdf
use treemap::{TaggedTreeMapData, TreeMap};
mod treemap {
	use serde::Serialize;
	pub(super) type TaggedTreeMapData = Option<(Option<Box<dyn erased_serde::Serialize + Sync + Send + 'static>>, Option<String>)>;

	#[derive(Serialize)]
	pub(super) struct Square {
		pub(super) data: TaggedTreeMapData,
		pub(super) x: f64,
		pub(super) y: f64,
		pub(super) w: f64,
		pub(super) h: f64,
	}

	pub(super) struct TreeMap {
		pub(super) squares: Vec<Square>,
		pub(super) data: Vec<TaggedTreeMapData>,
		pub(super) x: f64,
		pub(super) y: f64,
		pub(super) w: f64,
		pub(super) h: f64,
	}
	impl TreeMap {
		pub(super) fn new(w: f64, h: f64) -> Self {
			Self {
				data: Vec::new(),
				squares: Vec::new(),
				x: 0.,
				y: 0.,
				w,
				h,
			}
		}

		pub(super) fn process(&mut self, data_sizes: Vec<f64>, total_size: f64) {
			if data_sizes.is_empty() {
				return;
			}

			let scaled: Vec<f64> = data_sizes.into_iter().map(|x| (x * self.h * self.w) / total_size).collect();
			self.squarify(&scaled);
		}

		fn squarify(&mut self, squares: &[f64]) {
			let last = squares.len() - 1;
			let mut row_start = 0;
			let (mut w, mut vertical) = self.min_width();

			for next in 1..last {
				if self.worst_ratio(&squares[row_start..next], w) < self.worst_ratio(&squares[row_start..=next], w) {
					self.layout_row(&squares[row_start..next], w, vertical);
					row_start = next;
					(w, vertical) = self.min_width();
				}
			}

			if row_start < last {
				self.layout_row(&squares[row_start..last], w, vertical);
			}
			self.layout_row(&squares[last..], w, vertical);
		}

		fn worst_ratio(&self, row: &[f64], w: f64) -> f64 {
			let mut sum: f64 = 0.;
			let mut max: f64 = 0.;
			let mut min: f64 = f64::MAX;
			for row in row {
				sum += *row;
				max = max.max(*row);
				min = min.min(*row);
			}

			let sumsum = sum.powi(2);
			let ww = w.powi(2);

			f64::max((ww * max) / sumsum, sumsum / (ww * min))
		}

		fn min_width(&self) -> (f64, bool) {
			if self.h.powi(2) > self.w.powi(2) {
				(self.w, false)
			} else {
				(self.h, true)
			}
		}

		fn layout_row(&mut self, row: &[f64], w: f64, vertical: bool) {
			let row_height = row.iter().sum::<f64>() / w;

			for row in row {
				let row_width = *row / row_height;
				self.squares.push(if vertical {
					let data = Square {
						x: self.x,
						y: self.y,
						w: row_height,
						h: row_width,
						data: self.data[self.squares.len()].take(),
					};
					self.y += row_width;
					data
				} else {
					let data = Square {
						x: self.x,
						y: self.y,
						w: row_width,
						h: row_height,
						data: self.data[self.squares.len()].take(),
					};
					self.x += row_width;
					data
				});
			}

			if vertical {
				self.x += row_height;
				self.y -= w;
				self.w -= row_height;
			} else {
				self.x -= w;
				self.y += row_height;
				self.h -= row_height;
			}
		}
	}
}

pub struct AddonSizeAnalyzer;
impl AddonSizeAnalyzer {
	pub fn init() -> Self {
		Self {}
	}

	pub fn compute(&'static self, w: f64, h: f64) -> Transaction {
		let transaction = transaction!();
		let transaction_ref = transaction.clone();

		THREAD_POOL.spawn(move || {
			transaction.status("FS_ANALYZER_DISCOVERING");

			let addons = game_addons!().get_addons().clone();
			if addons.is_empty() {
				transaction.error("ERR_NO_ADDONS_FOUND", turbonone!());
				return;
			}

			transaction.status("FS_ANALYZER_COMPUTING");

			let (addons, total_size) = self.count(addons, &transaction);

			if transaction.aborted() {
				return;
			}

			transaction.status("FS_ANALYZER_TAGGIFYING");

			let treemap = self.taggify(addons, w, h, total_size, &transaction);

			if transaction.aborted() {
				return;
			}

			transaction.status("FS_ANALYZER_SERIALIZING");
			transaction.progress(1.);

			transaction.finished(Some(treemap.squares));
		});

		transaction_ref
	}

	fn count(&'static self, mut addons: Vec<Arc<Addon>>, transaction: &Transaction) -> (Vec<Arc<Addon>>, u64) {
		let mut ids: Vec<PublishedFileId> = Vec::with_capacity(addons.len());

		let mut total_size = 0;
		let total = addons.len() as f64;
		for (i, vpk) in addons.iter().enumerate() {
			total_size += vpk.installed().size;

			if let Some(ref id) = vpk.installed().id {
				ids.push(*id);
			}

			transaction.progress(((i as f64) / total) / 3.);
		}

		steam!().fetch_workshop_items(ids);

		addons.sort_by_key(|addon| Reverse(addon.installed().size));
		(addons, total_size)
	}

	fn taggify(&self, vpk_files: Vec<Arc<Addon>>, w: f64, h: f64, total_size: u64, transaction: &Transaction) -> TreeMap {
		use indexmap::map::Entry::{Occupied, Vacant};

		let mut master_treemap = TreeMap::new(w, h);

		let total_files = vpk_files.len() as f64;

		let mut tag_total_sizes: IndexMap<String, f64> = IndexMap::new();
		let mut tag_sizes: IndexMap<String, Vec<f64>> = IndexMap::new();
		let mut tag_data: IndexMap<String, Vec<TaggedTreeMapData>> = IndexMap::new();
		for (i, vpk) in vpk_files.into_iter().enumerate() {
			let tag = vpk
				.installed()
				.metadata
				.as_ref()
				.and_then(|metadata| metadata.addon_type.as_deref())
				.unwrap_or("addon")
				.to_lowercase();

			match tag_data.entry(tag.clone()) {
				Occupied(mut o) => {
					let total_tag_sizes = tag_total_sizes.get_mut(&tag).unwrap();
					*total_tag_sizes += vpk.installed().size as f64;

					tag_sizes.get_mut(&tag).unwrap().push(vpk.installed().size as f64);

					let vpk_files = o.get_mut();
					vpk_files.push(Some((Some(Box::new(vpk)), None)));
				}
				Vacant(v) => {
					tag_total_sizes.insert(tag.clone(), vpk.installed().size as f64);

					tag_sizes.insert(tag, vec![vpk.installed().size as f64]);

					v.insert(vec![Some((Some(Box::new(vpk)), None))]);
				}
			}

			transaction.progress(0.33 + (((i as f64) / total_files) / 3.));
		}

		for tag in tag_total_sizes.keys() {
			master_treemap.data.push(Some((None, Some(tag.clone()))));
		}

		master_treemap.process(tag_total_sizes.values().cloned().collect(), total_size as f64);

		rayon::scope(|scope| {
			let total_squares_i = master_treemap.squares.len(); // TODO is this = to something?
			let total_squares_f = total_squares_i as f64; // TODO is this = to something?

			for (i, square) in master_treemap.squares.chunks_exact_mut(1).enumerate() {
				if transaction.aborted() {
					break;
				}

				let square = square.get_mut(0).unwrap();

				let (_, tag) = square.data.as_ref().unwrap();
				let tag = tag.as_ref().unwrap().clone();

				let tag_total_size = tag_total_sizes.remove(&tag).unwrap();
				let tag_sizes = tag_sizes.remove(&tag).unwrap();
				let tag_data = tag_data.remove(&tag).unwrap();

				let transaction = transaction.clone();
				scope.spawn(move |_| {
					if transaction.aborted() {
						return;
					}

					let padding = (f64::min(square.w, square.h) * 0.05).ceil();
					let mut treemap = TreeMap::new(square.w.floor() - padding, square.h.floor() - padding);

					treemap.data = tag_data;
					treemap.process(tag_sizes, tag_total_size);

					square.data = Some((Some(Box::new(treemap.squares)), Some(tag.clone())));

					transaction.progress(0.66 + (((i as f64) / total_squares_f) / 3.));
				});
			}
		});

		master_treemap
	}
}

#[tauri::command]
pub fn addon_size_analyzer(w: f64, h: f64) -> Transaction {
	crate::ADDON_SIZE_ANALYZER.compute(w, h)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn layout(sizes: &[f64], w: f64, h: f64) -> Vec<[f64; 4]> {
		let mut treemap = TreeMap::new(w, h);
		treemap.data = sizes.iter().map(|_| None).collect();
		treemap.process(sizes.to_vec(), sizes.iter().sum());
		treemap.squares.iter().map(|square| [square.x, square.y, square.w, square.h].map(|value| (value * 100.).round() / 100.)).collect()
	}

	#[test]
	fn boxes_fill_the_map_by_size() {
		assert_eq!(
			layout(&[6., 6., 4., 3., 2., 2., 1.], 6., 4.),
			[
				[0., 0., 3., 2.],
				[0., 2., 3., 2.],
				[3., 0., 1.71, 2.33],
				[4.71, 0., 1.29, 2.33],
				[3., 2.33, 1.2, 1.67],
				[4.2, 2.33, 1.2, 1.67],
				[5.4, 2.33, 0.6, 1.67],
			]
		);
	}

	#[test]
	fn a_single_addon_fills_the_whole_map() {
		assert_eq!(layout(&[5.], 6., 4.), [[0., 0., 6., 4.]]);
	}

	#[test]
	fn a_very_large_collection_is_laid_out() {
		assert_eq!(layout(&vec![1.; 20_000], 1600., 900.).len(), 20_000);
	}
}
