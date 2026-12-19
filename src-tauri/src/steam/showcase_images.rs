use std::{
	ffi::{c_char, CStr, CString},
	path::{Path, PathBuf},
	ptr,
};

use serde::{Deserialize, Serialize};
use steamworks::sys::{self, EItemPreviewType, ISteamUGC};

use super::{
	publishing::{own_process, PublishError},
	remote_storage::{accept, check, SteamSession, UploadError, CONSUMER_APP_ID},
};

pub const IMAGES_PROCESS_ARGUMENT: &str = "showcase-images-process";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShowcaseImage {
	index: u32,
	url: String,
	name: String,
	is_image: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChosenImage {
	index: u32,
	url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplacedImage {
	index: u32,
	url: String,
	path: PathBuf,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ImageChanges {
	pub add: Vec<PathBuf>,
	pub replace: Vec<ReplacedImage>,
	pub remove: Vec<ChosenImage>,
}
impl ImageChanges {
	pub fn is_empty(&self) -> bool {
		self.add.is_empty() && self.replace.is_empty() && self.remove.is_empty()
	}

	pub fn files(&self) -> impl Iterator<Item = &PathBuf> {
		self.add.iter().chain(self.replace.iter().map(|image| &image.path))
	}

	fn matches(&self, current: &[ShowcaseImage]) -> bool {
		let replaced = self.replace.iter().map(|image| (image.index, &image.url));
		let removed = self.remove.iter().map(|image| (image.index, &image.url));
		replaced
			.chain(removed)
			.all(|(index, url)| current.iter().any(|image| image.is_image && image.index == index && &image.url == url))
	}

	fn removal_order(&self) -> Vec<u32> {
		let mut indexes: Vec<u32> = self.remove.iter().map(|image| image.index).collect();
		indexes.sort_unstable_by(|a, b| b.cmp(a));
		indexes
	}
}

fn steam_path(path: &Path) -> Result<CString, UploadError> {
	Ok(CString::new(path.to_string_lossy().as_bytes())?)
}

fn read_text(buffer: &[c_char]) -> String {
	unsafe { CStr::from_ptr(buffer.as_ptr()) }.to_string_lossy().into_owned()
}

struct ImagesQuery {
	ugc: *mut ISteamUGC,
	handle: sys::UGCQueryHandle_t,
}
impl Drop for ImagesQuery {
	fn drop(&mut self) {
		unsafe { sys::SteamAPI_ISteamUGC_ReleaseQueryUGCRequest(self.ugc, self.handle) };
	}
}

impl SteamSession {
	fn showcase_images(&self, mut id: u64) -> Result<Vec<ShowcaseImage>, UploadError> {
		let ugc = self.ugc()?;
		let query = ImagesQuery {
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
				Ok(ShowcaseImage {
					index,
					url: read_text(&url),
					name: read_text(&name),
					is_image: kind == EItemPreviewType::k_EItemPreviewType_Image,
				})
			})
			.collect()
	}

	pub fn change_showcase_images(&self, id: u64, changes: &ImageChanges, change_note: Option<&str>) -> Result<(), UploadError> {
		if !changes.matches(&self.showcase_images(id)?) {
			return Err(UploadError::ImagesChanged);
		}

		let change_note = change_note.map(CString::new).transpose()?;
		let ugc = self.ugc()?;
		let call = unsafe {
			let update = sys::SteamAPI_ISteamUGC_StartItemUpdate(ugc, CONSUMER_APP_ID, id);
			for image in &changes.replace {
				let path = steam_path(&image.path)?;
				accept("images", sys::SteamAPI_ISteamUGC_UpdateItemPreviewFile(ugc, update, image.index, path.as_ptr()))?;
			}
			for path in &changes.add {
				let path = steam_path(path)?;
				accept(
					"images",
					sys::SteamAPI_ISteamUGC_AddItemPreviewFile(ugc, update, path.as_ptr(), EItemPreviewType::k_EItemPreviewType_Image),
				)?;
			}
			for index in changes.removal_order() {
				accept("images", sys::SteamAPI_ISteamUGC_RemoveItemPreview(ugc, update, index))?;
			}
			sys::SteamAPI_ISteamUGC_SubmitItemUpdate(ugc, update, change_note.as_ref().map_or(ptr::null(), |note| note.as_ptr()))
		};
		let result: sys::SubmitItemUpdateResult_t = self.wait_for(call, sys::SubmitItemUpdateResult_t_k_iCallback as i32)?;
		check(result.m_eResult)
	}
}

pub fn run_images_process(id: Option<u64>) {
	let images = id
		.ok_or(UploadError::InvalidField("id"))
		.and_then(|id| SteamSession::connect(CONSUMER_APP_ID)?.showcase_images(id))
		.map_err(|error| error.to_string());
	std::println!("{}", json!(images));
}

#[tauri::command]
pub fn showcase_images(id: u64) -> Result<Vec<ShowcaseImage>, String> {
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

	fn image(index: u32, url: &str) -> ShowcaseImage {
		ShowcaseImage { index, url: url.to_owned(), name: String::new(), is_image: true }
	}

	fn chosen(index: u32, url: &str) -> ChosenImage {
		ChosenImage { index, url: url.to_owned() }
	}

	#[test]
	fn changes_are_refused_when_the_images_moved() {
		let current = [image(0, "a"), image(1, "b")];
		let remove = |chosen| ImageChanges { remove: vec![chosen], ..Default::default() };
		assert!(remove(chosen(1, "b")).matches(&current));
		assert!(!remove(chosen(0, "b")).matches(&current));
		assert!(!remove(chosen(2, "c")).matches(&current));

		let replace = |index| ImageChanges {
			replace: vec![ReplacedImage { index, url: "a".to_owned(), path: "new.png".into() }],
			..Default::default()
		};
		assert!(replace(0).matches(&current));
		assert!(!replace(1).matches(&current));
	}

	#[test]
	fn videos_are_never_changed() {
		let video = ShowcaseImage { is_image: false, ..image(0, "a") };
		assert!(!ImageChanges { remove: vec![chosen(0, "a")], ..Default::default() }.matches(&[video]));
	}

	#[test]
	fn images_are_removed_from_the_end() {
		let changes = ImageChanges { remove: vec![chosen(0, "a"), chosen(4, "e"), chosen(2, "c")], ..Default::default() };
		assert_eq!(changes.removal_order(), [4, 2, 0]);
	}

	#[test]
	fn reads_what_the_window_sends() {
		let sent = r#"{"add":["new.png"],"replace":[{"index":1,"url":"b","path":"other.jpg"}],"remove":[{"index":2,"url":"c"}]}"#;
		let changes: ImageChanges = serde_json::from_str(sent).unwrap();
		assert_eq!(changes.files().count(), 2);
		assert!(!changes.is_empty());
		assert!(ImageChanges::default().is_empty());
	}
}
