use std::{
	ffi::{c_char, CStr, CString},
	fs,
	path::{Path, PathBuf},
	ptr,
};

use image::ImageFormat;
use serde::{Deserialize, Serialize};
use steamworks::sys::{self, EHTTPMethod, EHTTPStatusCode, EItemPreviewType, ISteamHTTP, ISteamUGC};

use super::{
	publishing::{own_process, PublishError, WorkshopIcon},
	remote_storage::{accept, check, SteamSession, UploadError, CONSUMER_APP_ID},
};

pub const IMAGES_PROCESS_ARGUMENT: &str = "showcase-images-process";
const DOWNLOAD_TIMEOUT_MS: u32 = 30_000;
const VIDEO_ID_LENGTH: usize = 11;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
	Image,
	Video,
	Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShowcaseItem {
	index: u32,
	url: String,
	name: String,
	kind: ItemKind,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WantedItem {
	index: Option<u32>,
	path: Option<PathBuf>,
	video: Option<String>,
}
impl WantedItem {
	fn has_new_content(&self) -> bool {
		self.path.is_some() || self.video.is_some()
	}
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShowcaseChanges {
	expected: Option<Vec<String>>,
	items: Vec<WantedItem>,
}

#[derive(Debug, PartialEq)]
struct Plan<'a> {
	update: Vec<(u32, &'a WantedItem)>,
	add: Vec<&'a WantedItem>,
	remove: Vec<u32>,
}

impl ShowcaseChanges {
	pub fn validate(&self) -> Result<(), PublishError> {
		for item in &self.items {
			if let Some(path) = &item.path {
				WorkshopIcon::new(path)?;
			}
			if let Some(video) = &item.video {
				accept("images", is_video_id(video))?;
			}
		}
		Ok(())
	}

	fn plan(&self, current: &[ShowcaseItem]) -> Result<Plan<'_>, UploadError> {
		let is_same_list = self
			.expected
			.as_ref()
			.map_or(true, |expected| expected.iter().eq(current.iter().map(|item| &item.url)));
		let is_known = |index: u32| self.expected.is_some() && (index as usize) < current.len();
		if !is_same_list || !self.items.iter().filter_map(|item| item.index).all(is_known) {
			return Err(UploadError::ImagesChanged);
		}

		let mut previous = None;
		let in_place = self
			.items
			.iter()
			.take_while(|item| {
				let follows = item.index > previous;
				previous = item.index;
				follows
			})
			.count();
		let (kept, added) = self.items.split_at(in_place);
		let remove = match self.expected {
			Some(_) => (0..current.len() as u32).rev().filter(|index| kept.iter().all(|item| item.index != Some(*index))).collect(),
			None => Vec::new(),
		};
		Ok(Plan {
			update: kept
				.iter()
				.filter(|item| item.has_new_content())
				.filter_map(|item| Some((item.index?, item)))
				.collect(),
			add: added.iter().collect(),
			remove,
		})
	}
}

fn is_video_id(id: &str) -> bool {
	id.len() == VIDEO_ID_LENGTH && id.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

fn safe_file_name(name: &str, format: ImageFormat) -> String {
	let extension = match format {
		ImageFormat::Png => "png",
		ImageFormat::Gif => "gif",
		_ => "jpg",
	};
	let stem = Path::new(name).file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
	let stem = stem.replace(|character: char| character.is_control() || "<>:\"/\\|?*".contains(character), "_");
	format!("{}.{extension}", if stem.is_empty() { "image" } else { &stem })
}

fn steam_path(path: &Path) -> Result<CString, UploadError> {
	Ok(CString::new(path.to_string_lossy().as_bytes())?)
}

fn read_text(buffer: &[c_char]) -> String {
	unsafe { CStr::from_ptr(buffer.as_ptr()) }.to_string_lossy().into_owned()
}

struct ItemsQuery {
	ugc: *mut ISteamUGC,
	handle: sys::UGCQueryHandle_t,
}
impl Drop for ItemsQuery {
	fn drop(&mut self) {
		unsafe { sys::SteamAPI_ISteamUGC_ReleaseQueryUGCRequest(self.ugc, self.handle) };
	}
}

struct Download {
	http: *mut ISteamHTTP,
	handle: sys::HTTPRequestHandle,
}
impl Drop for Download {
	fn drop(&mut self) {
		unsafe { sys::SteamAPI_ISteamHTTP_ReleaseHTTPRequest(self.http, self.handle) };
	}
}

enum Content {
	File(CString),
	Video(CString),
}

impl SteamSession {
	fn showcase_items(&self, mut id: u64) -> Result<Vec<ShowcaseItem>, UploadError> {
		let ugc = self.ugc()?;
		let query = ItemsQuery {
			ugc,
			handle: unsafe { sys::SteamAPI_ISteamUGC_CreateQueryUGCDetailsRequest(ugc, &mut id, 1) },
		};
		let call = unsafe {
			sys::SteamAPI_ISteamUGC_SetReturnAdditionalPreviews(ugc, query.handle, true);
			sys::SteamAPI_ISteamUGC_SetAllowCachedResponse(ugc, query.handle, 0);
			sys::SteamAPI_ISteamUGC_SendQueryUGCRequest(ugc, query.handle)
		};
		let completed: sys::SteamUGCQueryCompleted_t = self.wait_for(call, sys::SteamUGCQueryCompleted_t_k_iCallback as i32)?;
		check(completed.m_eResult)?;

		let count = unsafe { sys::SteamAPI_ISteamUGC_GetQueryUGCNumAdditionalPreviews(ugc, query.handle, 0) };
		(0..count)
			.map(|index| {
				let (mut url, mut name): ([c_char; 1024], [c_char; 260]) = ([0; 1024], [0; 260]);
				let mut kind = EItemPreviewType::k_EItemPreviewType_Image;
				let found = unsafe {
					sys::SteamAPI_ISteamUGC_GetQueryUGCAdditionalPreview(
						ugc,
						query.handle,
						0,
						index,
						url.as_mut_ptr(),
						url.len() as u32,
						name.as_mut_ptr(),
						name.len() as u32,
						&mut kind,
					)
				};
				found.then_some(()).ok_or(UploadError::NoResponse)?;
				Ok(ShowcaseItem {
					index,
					url: read_text(&url),
					name: read_text(&name),
					kind: match kind {
						EItemPreviewType::k_EItemPreviewType_Image => ItemKind::Image,
						EItemPreviewType::k_EItemPreviewType_YouTubeVideo => ItemKind::Video,
						_ => ItemKind::Other,
					},
				})
			})
			.collect()
	}

	fn download(&self, url: &str) -> Result<Vec<u8>, UploadError> {
		let url = CString::new(url)?;
		let http = unsafe { sys::SteamAPI_SteamHTTP_v003() };
		if http.is_null() {
			return Err(UploadError::SteamUnavailable("missing Steam interface".to_owned()));
		}
		let request = Download {
			http,
			handle: unsafe { sys::SteamAPI_ISteamHTTP_CreateHTTPRequest(http, EHTTPMethod::k_EHTTPMethodGET, url.as_ptr()) },
		};
		let mut call = 0;
		let sent = unsafe {
			sys::SteamAPI_ISteamHTTP_SetHTTPRequestAbsoluteTimeoutMS(http, request.handle, DOWNLOAD_TIMEOUT_MS);
			sys::SteamAPI_ISteamHTTP_SendHTTPRequest(http, request.handle, &mut call)
		};
		sent.then_some(()).ok_or(UploadError::NoResponse)?;
		let completed: sys::HTTPRequestCompleted_t = self.wait_for(call, sys::HTTPRequestCompleted_t_k_iCallback as i32)?;
		let (is_successful, status, size) = (completed.m_bRequestSuccessful, completed.m_eStatusCode, completed.m_unBodySize);
		if !is_successful || status != EHTTPStatusCode::k_EHTTPStatusCode200OK {
			return Err(UploadError::NoResponse);
		}
		let mut body = vec![0; size as usize];
		let received = unsafe { sys::SteamAPI_ISteamHTTP_GetHTTPResponseBodyData(http, request.handle, body.as_mut_ptr(), size) };
		received.then_some(body).ok_or(UploadError::NoResponse)
	}

	fn content(&self, wanted: &WantedItem, current: &[ShowcaseItem], folder: &Path) -> Result<Content, PublishError> {
		if let Some(path) = &wanted.path {
			return Ok(Content::File(steam_path(path)?));
		}
		let existing = wanted.index.and_then(|index| current.get(index as usize));
		let video = wanted.video.as_ref().or(existing.filter(|item| item.kind == ItemKind::Video).map(|item| &item.url));
		if let Some(video) = video {
			accept("images", is_video_id(video))?;
			return Ok(Content::Video(CString::new(video.as_str()).map_err(UploadError::from)?));
		}
		let image = existing
			.filter(|item| item.kind == ItemKind::Image)
			.ok_or(UploadError::InvalidField("images"))?;
		let bytes = self.download(&image.url)?;
		let folder = folder.join(format!("showcase_{}", image.index));
		fs::create_dir_all(&folder)?;
		let path = folder.join(safe_file_name(&image.name, image::guess_format(&bytes)?));
		fs::write(&path, bytes)?;
		WorkshopIcon::new(&path)?;
		Ok(Content::File(steam_path(&path)?))
	}

	pub fn change_showcase(&self, id: u64, changes: &ShowcaseChanges, change_note: Option<&str>, folder: &Path) -> Result<(), PublishError> {
		let current = self.showcase_items(id)?;
		let plan = changes.plan(&current)?;
		let updates = plan
			.update
			.iter()
			.map(|(index, item)| Ok((*index, self.content(item, &current, folder)?)))
			.collect::<Result<Vec<_>, PublishError>>()?;
		let additions = plan
			.add
			.iter()
			.map(|item| self.content(item, &current, folder))
			.collect::<Result<Vec<_>, PublishError>>()?;

		let change_note = change_note.map(CString::new).transpose().map_err(UploadError::from)?;
		let ugc = self.ugc()?;
		let call = unsafe {
			let update = sys::SteamAPI_ISteamUGC_StartItemUpdate(ugc, CONSUMER_APP_ID, id);
			for (index, content) in &updates {
				let accepted = match content {
					Content::File(path) => sys::SteamAPI_ISteamUGC_UpdateItemPreviewFile(ugc, update, *index, path.as_ptr()),
					Content::Video(video) => sys::SteamAPI_ISteamUGC_UpdateItemPreviewVideo(ugc, update, *index, video.as_ptr()),
				};
				accept("images", accepted)?;
			}
			for content in &additions {
				let accepted = match content {
					Content::File(path) => {
						sys::SteamAPI_ISteamUGC_AddItemPreviewFile(ugc, update, path.as_ptr(), EItemPreviewType::k_EItemPreviewType_Image)
					}
					Content::Video(video) => sys::SteamAPI_ISteamUGC_AddItemPreviewVideo(ugc, update, video.as_ptr()),
				};
				accept("images", accepted)?;
			}
			for index in &plan.remove {
				accept("images", sys::SteamAPI_ISteamUGC_RemoveItemPreview(ugc, update, *index))?;
			}
			sys::SteamAPI_ISteamUGC_SubmitItemUpdate(ugc, update, change_note.as_ref().map_or(ptr::null(), |note| note.as_ptr()))
		};
		let result: sys::SubmitItemUpdateResult_t = self.wait_for(call, sys::SubmitItemUpdateResult_t_k_iCallback as i32)?;
		Ok(check(result.m_eResult)?)
	}
}

pub fn run_images_process(id: Option<u64>) {
	let items = id
		.ok_or(UploadError::InvalidField("id"))
		.and_then(|id| SteamSession::connect(CONSUMER_APP_ID)?.showcase_items(id))
		.map_err(|error| error.to_string());
	std::println!("{}", json!(items));
}

#[tauri::command]
pub fn showcase_images(id: u64) -> Result<Vec<ShowcaseItem>, String> {
	let output = own_process(&[IMAGES_PROCESS_ARGUMENT, &id.to_string()])
		.and_then(|mut process| process.output())
		.map_err(|error| PublishError::from(error).to_string())?;
	output
		.stdout
		.split(|byte| *byte == b'\n')
		.find_map(|line| serde_json::from_slice(line).ok())
		.unwrap_or_else(|| Err("ERR_UNKNOWN".to_owned()))
}

#[cfg(test)]
mod tests {
	use super::*;

	fn listed(urls: &[&str]) -> Vec<ShowcaseItem> {
		let item = |(index, url): (usize, &&str)| ShowcaseItem {
			index: index as u32,
			url: url.to_string(),
			name: String::new(),
			kind: ItemKind::Image,
		};
		urls.iter().enumerate().map(item).collect()
	}

	fn keep(index: u32) -> WantedItem {
		WantedItem { index: Some(index), ..Default::default() }
	}

	fn file(path: &str) -> WantedItem {
		WantedItem { path: Some(path.into()), ..Default::default() }
	}

	fn changes(expected: &[&str], items: Vec<WantedItem>) -> ShowcaseChanges {
		ShowcaseChanges { expected: Some(expected.iter().map(|url| url.to_string()).collect()), items }
	}

	const ABC: [&str; 3] = ["a", "b", "c"];

	#[test]
	fn changes_are_refused_when_the_list_is_different() {
		let wanted = changes(&ABC, vec![keep(0)]);
		assert!(wanted.plan(&listed(&ABC)).is_ok());
		for other in [&["a", "c", "b"][..], &["a", "b"], &["a", "b", "c", "d"]] {
			assert!(matches!(wanted.plan(&listed(other)), Err(UploadError::ImagesChanged)), "{other:?}");
		}
		assert!(matches!(changes(&ABC, vec![keep(3)]).plan(&listed(&ABC)), Err(UploadError::ImagesChanged)));
	}

	#[test]
	fn items_that_stay_in_order_are_not_sent_again() {
		let replaced = WantedItem { index: Some(1), ..file("other.png") };
		let wanted = changes(&ABC, vec![replaced.clone(), keep(2), file("new.png")]);
		let plan = wanted.plan(&listed(&ABC)).unwrap();
		assert_eq!(plan, Plan { update: vec![(1, &replaced)], add: vec![&file("new.png")], remove: vec![0] });
	}

	#[test]
	fn items_are_removed_from_the_end() {
		let wanted = changes(&["a", "b", "c", "d"], vec![keep(1)]);
		assert_eq!(wanted.plan(&listed(&["a", "b", "c", "d"])).unwrap().remove, [3, 2, 0]);
	}

	#[test]
	fn a_new_order_adds_the_moved_items_again() {
		let wanted = changes(&ABC, vec![keep(0), keep(2), keep(1)]);
		let plan = wanted.plan(&listed(&ABC)).unwrap();
		assert_eq!(plan, Plan { update: vec![], add: vec![&keep(1)], remove: vec![1] });

		let new_first = changes(&ABC, vec![file("new.png"), keep(0), keep(1), keep(2)]);
		let plan = new_first.plan(&listed(&ABC)).unwrap();
		assert_eq!((plan.add.len(), plan.remove), (4, vec![2, 1, 0]));
	}

	#[test]
	fn without_a_known_list_items_are_only_added() {
		let wanted = ShowcaseChanges { expected: None, items: vec![file("new.png")] };
		let plan = wanted.plan(&listed(&ABC)).unwrap();
		assert_eq!(plan, Plan { update: vec![], add: vec![&file("new.png")], remove: vec![] });
		let unsafe_change = ShowcaseChanges { expected: None, items: vec![keep(0)] };
		assert!(matches!(unsafe_change.plan(&listed(&ABC)), Err(UploadError::ImagesChanged)));
	}

	#[test]
	fn reads_what_the_window_sends() {
		let sent = r#"{"expected":["a","b"],"items":[{"index":1,"path":"other.jpg"},{"video":"jHgZh4GV9G0"}]}"#;
		let wanted: ShowcaseChanges = serde_json::from_str(sent).unwrap();
		assert_eq!(wanted.items[0], WantedItem { index: Some(1), ..file("other.jpg") });
		assert_eq!(wanted.items[1].video.as_deref(), Some("jHgZh4GV9G0"));
		assert!(serde_json::from_str::<ShowcaseChanges>(r#"{"expected":null,"items":[]}"#).unwrap().expected.is_none());
	}

	#[test]
	fn only_video_ids_are_accepted() {
		let video = |id: &str| changes(&[], vec![WantedItem { video: Some(id.to_owned()), ..Default::default() }]);
		assert!(video("jHgZh4GV9G0").validate().is_ok());
		for id in ["", "short", "https://youtu.be/jHgZh4GV9G0", "jHgZh4GV9G&"] {
			assert!(video(id).validate().is_err(), "{id}");
		}
	}

	#[test]
	fn downloaded_images_get_a_safe_name() {
		assert_eq!(safe_file_name("night.jpeg", ImageFormat::Jpeg), "night.jpg");
		assert_eq!(safe_file_name("..\\..\\a:b.png", ImageFormat::Gif), "a_b.gif");
		assert_eq!(safe_file_name("", ImageFormat::Png), "image.png");
	}
}
