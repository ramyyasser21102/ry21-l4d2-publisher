use std::{
	ffi::{c_char, CStr, CString, NulError},
	fmt::Display,
	fs::File,
	io::Read,
	path::Path,
	ptr,
	time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use steamworks::{
	sys::{self, ERemoteStoragePublishedFileVisibility, EResult, EWorkshopFileType, ISteamRemoteStorage, ISteamUGC, ISteamUtils},
	PublishedFileVisibility, SteamError,
};

use crate::game;

const CLOUD_FOLDER: &str = "l4d2publisher";
const CHUNK_SIZE: usize = 8 * 1024 * 1024;
const STALE_AFTER_MILLISECONDS: u128 = 24 * 60 * 60 * 1000;

#[derive(Debug)]
pub enum UploadError {
	SteamUnavailable(String),
	CloudUnavailable,
	CloudQuotaExceeded { needed: u64, available: u64 },
	CloudWriteFailed,
	InvalidField(&'static str),
	InvalidText,
	Io(std::io::Error),
	Steam(SteamError),
	ImagesChanged,
	NoResponse,
	Cancelled,
}
impl Display for UploadError {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		match self {
			UploadError::SteamUnavailable(reason) => write!(f, "ERR_STEAM_UNAVAILABLE:{reason}"),
			UploadError::CloudUnavailable => write!(f, "ERR_CLOUD_UNAVAILABLE"),
			UploadError::CloudQuotaExceeded { needed, available } => write!(f, "ERR_CLOUD_QUOTA:{needed}/{available}"),
			UploadError::CloudWriteFailed => write!(f, "ERR_CLOUD_WRITE"),
			UploadError::InvalidField(field) => write!(f, "ERR_INVALID_FIELD:{field}"),
			UploadError::InvalidText => write!(f, "ERR_INVALID_TEXT"),
			UploadError::Io(error) => write!(f, "ERR_PATH_IO_ERROR:{error}"),
			UploadError::Steam(error) => write!(f, "ERR_STEAM_ERROR:{error}"),
			UploadError::ImagesChanged => write!(f, "ERR_IMAGES_CHANGED"),
			UploadError::NoResponse => write!(f, "ERR_STEAM_NO_RESPONSE"),
			UploadError::Cancelled => write!(f, "ERR_CANCELLED"),
		}
	}
}
impl From<std::io::Error> for UploadError {
	fn from(error: std::io::Error) -> Self {
		UploadError::Io(error)
	}
}
impl From<NulError> for UploadError {
	fn from(_: NulError) -> Self {
		UploadError::InvalidText
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Visibility {
	Public,
	FriendsOnly,
	Private,
	Unlisted,
}
impl From<Visibility> for ERemoteStoragePublishedFileVisibility {
	fn from(visibility: Visibility) -> Self {
		use ERemoteStoragePublishedFileVisibility::*;
		match visibility {
			Visibility::Public => k_ERemoteStoragePublishedFileVisibilityPublic,
			Visibility::FriendsOnly => k_ERemoteStoragePublishedFileVisibilityFriendsOnly,
			Visibility::Private => k_ERemoteStoragePublishedFileVisibilityPrivate,
			Visibility::Unlisted => k_ERemoteStoragePublishedFileVisibilityUnlisted,
		}
	}
}

impl From<PublishedFileVisibility> for Visibility {
	fn from(visibility: PublishedFileVisibility) -> Self {
		match visibility {
			PublishedFileVisibility::Public => Visibility::Public,
			PublishedFileVisibility::FriendsOnly => Visibility::FriendsOnly,
			PublishedFileVisibility::Private => Visibility::Private,
			PublishedFileVisibility::Unlisted => Visibility::Unlisted,
		}
	}
}

pub struct NewItem<'a> {
	pub content: &'a Path,
	pub content_name: Option<&'a str>,
	pub preview: &'a Path,
	pub title: &'a str,
	pub description: &'a str,
	pub visibility: Visibility,
	pub tags: &'a [String],
}

#[derive(Default)]
pub struct ItemChanges<'a> {
	pub content: Option<&'a Path>,
	pub content_name: Option<&'a str>,
	pub preview: Option<&'a Path>,
	pub title: Option<&'a str>,
	pub description: Option<&'a str>,
	pub visibility: Option<Visibility>,
	pub tags: Option<&'a [String]>,
	pub change_note: Option<&'a str>,
}

pub enum UploadStep {
	Uploading(f64),
	Committing,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Published {
	pub id: u64,
	pub needs_legal_agreement: bool,
	pub images_error: Option<String>,
}

impl Published {
	pub fn unchanged(id: u64) -> Self {
		Self {
			id,
			needs_legal_agreement: false,
			images_error: None,
		}
	}
}

pub struct SteamTags {
	_strings: Vec<CString>,
	pointers: Vec<*const c_char>,
}
impl SteamTags {
	pub fn new(tags: &[String]) -> Result<Self, UploadError> {
		let strings = tags.iter().map(|tag| CString::new(tag.as_str())).collect::<Result<Vec<_>, _>>()?;
		let pointers = strings.iter().map(|tag| tag.as_ptr()).collect();
		Ok(Self { _strings: strings, pointers })
	}

	pub fn as_steam_array(&mut self) -> sys::SteamParamStringArray_t {
		sys::SteamParamStringArray_t {
			m_ppStrings: self.pointers.as_mut_ptr(),
			m_nNumStrings: self.pointers.len() as i32,
		}
	}
}

pub struct SteamSession {
	storage: *mut ISteamRemoteStorage,
	utils: *mut ISteamUtils,
}
impl SteamSession {
	pub fn connect(app_id: u32) -> Result<Self, UploadError> {
		std::env::set_var("SteamAppId", app_id.to_string());
		std::env::set_var("SteamGameId", app_id.to_string());

		let mut message: sys::SteamErrMsg = [0; 1024];
		let result = unsafe { sys::SteamInternal_SteamAPI_Init(ptr::null(), &mut message) };
		if result != sys::ESteamAPIInitResult::k_ESteamAPIInitResult_OK {
			let message = unsafe { CStr::from_ptr(message.as_ptr()) };
			return Err(UploadError::SteamUnavailable(message.to_string_lossy().into_owned()));
		}

		let session = unsafe {
			Self {
				storage: sys::SteamAPI_SteamRemoteStorage_v016(),
				utils: sys::SteamAPI_SteamUtils_v010(),
			}
		};
		if session.storage.is_null() || session.utils.is_null() {
			return Err(UploadError::SteamUnavailable("missing Steam interface".to_owned()));
		}
		Ok(session)
	}

	pub fn connect_as_creator(id: u64, authoring_tools_app_id: u32) -> Result<Self, UploadError> {
		let session = Self::connect(authoring_tools_app_id)?;
		let creator_app_id = session.creator_app_id(id)?;
		if creator_app_id == authoring_tools_app_id {
			return Ok(session);
		}
		drop(session);
		Self::connect(creator_app_id)
	}

	fn creator_app_id(&self, id: u64) -> Result<u32, UploadError> {
		let call = unsafe { sys::SteamAPI_ISteamRemoteStorage_GetPublishedFileDetails(self.storage, id, 0) };
		let details: sys::RemoteStorageGetPublishedFileDetailsResult_t =
			self.wait_for(call, sys::RemoteStorageGetPublishedFileDetailsResult_t_k_iCallback as i32)?;
		check(details.m_eResult)?;
		if details.m_nConsumerAppID != game().app_id.0 {
			return Err(UploadError::InvalidField("id"));
		}
		Ok(details.m_nCreatorAppID)
	}

	pub fn ugc(&self) -> Result<*mut ISteamUGC, UploadError> {
		let ugc = unsafe { sys::SteamAPI_SteamUGC_v018() };
		(!ugc.is_null())
			.then_some(ugc)
			.ok_or_else(|| UploadError::SteamUnavailable("missing Steam interface".to_owned()))
	}

	pub fn delete_stale_files(&self) {
		let now = now_in_milliseconds();
		unsafe {
			for index in (0..sys::SteamAPI_ISteamRemoteStorage_GetFileCount(self.storage)).rev() {
				let name = sys::SteamAPI_ISteamRemoteStorage_GetFileNameAndSize(self.storage, index, &mut 0);
				if is_stale(&CStr::from_ptr(name).to_string_lossy(), now) {
					sys::SteamAPI_ISteamRemoteStorage_FileDelete(self.storage, name);
				}
			}
		}
	}

	pub fn available_cloud_bytes(&self) -> Result<u64, UploadError> {
		let (mut total, mut available) = (0, 0);
		if unsafe { sys::SteamAPI_ISteamRemoteStorage_GetQuota(self.storage, &mut total, &mut available) } {
			Ok(available)
		} else {
			Err(UploadError::CloudUnavailable)
		}
	}

	pub fn publish(&self, item: &NewItem, on_step: &dyn Fn(UploadStep) -> bool) -> Result<Published, UploadError> {
		let title = CString::new(item.title)?;
		let description = CString::new(item.description)?;
		let mut tags = SteamTags::new(item.tags)?;

		self.ensure_quota(&[item.content, item.preview])?;
		let vpk = self.write_cloud_file(item.content, item.content_name, on_step)?;
		let preview = self.write_cloud_file(item.preview, None, on_step)?;
		proceed(on_step(UploadStep::Committing))?;

		let call = unsafe {
			sys::SteamAPI_ISteamRemoteStorage_PublishWorkshopFile(
				self.storage,
				vpk.name.as_ptr(),
				preview.name.as_ptr(),
				game().app_id.0,
				title.as_ptr(),
				description.as_ptr(),
				item.visibility.into(),
				&mut tags.as_steam_array(),
				EWorkshopFileType::k_EWorkshopFileTypeCommunity,
			)
		};
		let result: sys::RemoteStoragePublishFileResult_t =
			self.wait_for(call, sys::RemoteStoragePublishFileResult_t_k_iCallback as i32)?;
		check(result.m_eResult)?;
		Ok(Published {
			id: result.m_nPublishedFileId,
			needs_legal_agreement: result.m_bUserNeedsToAcceptWorkshopLegalAgreement,
			images_error: None,
		})
	}

	pub fn update(&self, id: u64, changes: &ItemChanges, on_step: &dyn Fn(UploadStep) -> bool) -> Result<Published, UploadError> {
		let title = changes.title.map(CString::new).transpose()?;
		let description = changes.description.map(CString::new).transpose()?;
		let change_note = changes.change_note.map(CString::new).transpose()?;
		let tags = changes.tags.map(SteamTags::new).transpose()?;

		let files: Vec<&Path> = [changes.content, changes.preview].into_iter().flatten().collect();
		self.ensure_quota(&files)?;
		let vpk = changes
			.content
			.map(|path| self.write_cloud_file(path, changes.content_name, on_step))
			.transpose()?;
		let preview = changes.preview.map(|path| self.write_cloud_file(path, None, on_step)).transpose()?;
		proceed(on_step(UploadStep::Committing))?;

		let storage = self.storage;
		let result: sys::RemoteStorageUpdatePublishedFileResult_t = unsafe {
			let request = sys::SteamAPI_ISteamRemoteStorage_CreatePublishedFileUpdateRequest(storage, id);
			if request == sys::k_PublishedFileUpdateHandleInvalid {
				return Err(UploadError::InvalidField("id"));
			}
			if let Some(vpk) = &vpk {
				accept("file", sys::SteamAPI_ISteamRemoteStorage_UpdatePublishedFileFile(storage, request, vpk.name.as_ptr()))?;
			}
			if let Some(preview) = &preview {
				accept(
					"preview",
					sys::SteamAPI_ISteamRemoteStorage_UpdatePublishedFilePreviewFile(storage, request, preview.name.as_ptr()),
				)?;
			}
			if let Some(title) = &title {
				accept("title", sys::SteamAPI_ISteamRemoteStorage_UpdatePublishedFileTitle(storage, request, title.as_ptr()))?;
			}
			if let Some(description) = &description {
				accept(
					"description",
					sys::SteamAPI_ISteamRemoteStorage_UpdatePublishedFileDescription(storage, request, description.as_ptr()),
				)?;
			}
			if let Some(visibility) = changes.visibility {
				accept(
					"visibility",
					sys::SteamAPI_ISteamRemoteStorage_UpdatePublishedFileVisibility(storage, request, visibility.into()),
				)?;
			}
			if let Some(mut tags) = tags {
				accept("tags", sys::SteamAPI_ISteamRemoteStorage_UpdatePublishedFileTags(storage, request, &mut tags.as_steam_array()))?;
			}
			if let Some(change_note) = &change_note {
				accept(
					"changes",
					sys::SteamAPI_ISteamRemoteStorage_UpdatePublishedFileSetChangeDescription(storage, request, change_note.as_ptr()),
				)?;
			}
			let call = sys::SteamAPI_ISteamRemoteStorage_CommitPublishedFileUpdate(storage, request);
			self.wait_for(call, sys::RemoteStorageUpdatePublishedFileResult_t_k_iCallback as i32)?
		};
		check(result.m_eResult)?;
		Ok(Published {
			id,
			needs_legal_agreement: result.m_bUserNeedsToAcceptWorkshopLegalAgreement,
			images_error: None,
		})
	}

	pub fn delete(&self, id: u64) -> Result<(), UploadError> {
		let call = unsafe { sys::SteamAPI_ISteamRemoteStorage_DeletePublishedFile(self.storage, id) };
		let result: sys::RemoteStorageDeletePublishedFileResult_t =
			self.wait_for(call, sys::RemoteStorageDeletePublishedFileResult_t_k_iCallback as i32)?;
		check(result.m_eResult)
	}

	fn ensure_quota(&self, files: &[&Path]) -> Result<(), UploadError> {
		let mut needed = 0;
		for file in files {
			needed += file.metadata()?.len();
		}
		let available = self.available_cloud_bytes()?;
		if needed > available {
			return Err(UploadError::CloudQuotaExceeded { needed, available });
		}
		Ok(())
	}

	fn write_cloud_file(
		&self,
		source: &Path,
		name: Option<&str>,
		on_step: &dyn Fn(UploadStep) -> bool,
	) -> Result<CloudFile<'_>, UploadError> {
		let mut file = File::open(source)?;
		let total = file.metadata()?.len().max(1) as f64;
		let name = CString::new(name.map_or_else(|| cloud_file_name(source), str::to_owned))?;

		let stream = unsafe { sys::SteamAPI_ISteamRemoteStorage_FileWriteStreamOpen(self.storage, name.as_ptr()) };
		if stream == sys::k_UGCFileStreamHandleInvalid {
			return Err(UploadError::CloudWriteFailed);
		}
		let cancel = || unsafe { sys::SteamAPI_ISteamRemoteStorage_FileWriteStreamCancel(self.storage, stream) };

		let mut chunk = vec![0; CHUNK_SIZE];
		let mut written = 0;
		loop {
			let length = match file.read(&mut chunk) {
				Ok(0) => break,
				Ok(length) => length,
				Err(error) => {
					cancel();
					return Err(error.into());
				}
			};
			let accepted = unsafe {
				sys::SteamAPI_ISteamRemoteStorage_FileWriteStreamWriteChunk(self.storage, stream, chunk.as_ptr().cast(), length as i32)
			};
			if !accepted {
				cancel();
				return Err(UploadError::CloudWriteFailed);
			}
			written += length;
			if !on_step(UploadStep::Uploading(written as f64 / total)) {
				cancel();
				return Err(UploadError::Cancelled);
			}
		}

		if !unsafe { sys::SteamAPI_ISteamRemoteStorage_FileWriteStreamClose(self.storage, stream) } {
			return Err(UploadError::CloudWriteFailed);
		}
		Ok(CloudFile { session: self, name })
	}

	pub fn wait_for<T>(&self, call: sys::SteamAPICall_t, callback_id: i32) -> Result<T, UploadError> {
		self.wait_while(call, callback_id, &mut || {})
	}

	pub fn wait_while<T>(&self, call: sys::SteamAPICall_t, callback_id: i32, on_wait: &mut dyn FnMut()) -> Result<T, UploadError> {
		if call == 0 {
			return Err(UploadError::NoResponse);
		}

		let mut failed = false;
		while !unsafe { sys::SteamAPI_ISteamUtils_IsAPICallCompleted(self.utils, call, &mut failed) } {
			if !unsafe { sys::SteamAPI_IsSteamRunning() } {
				return Err(UploadError::NoResponse);
			}
			unsafe { sys::SteamAPI_RunCallbacks() };
			on_wait();
			sleep_ms!(50);
		}

		let mut result = std::mem::MaybeUninit::<T>::zeroed();
		let received = unsafe {
			sys::SteamAPI_ISteamUtils_GetAPICallResult(
				self.utils,
				call,
				result.as_mut_ptr().cast(),
				std::mem::size_of::<T>() as i32,
				callback_id,
				&mut failed,
			)
		};
		if received && !failed {
			Ok(unsafe { result.assume_init() })
		} else {
			Err(UploadError::NoResponse)
		}
	}
}
impl Drop for SteamSession {
	fn drop(&mut self) {
		unsafe { sys::SteamAPI_Shutdown() };
	}
}

struct CloudFile<'a> {
	session: &'a SteamSession,
	name: CString,
}
impl Drop for CloudFile<'_> {
	fn drop(&mut self) {
		unsafe { sys::SteamAPI_ISteamRemoteStorage_FileDelete(self.session.storage, self.name.as_ptr()) };
	}
}

pub fn check(result: EResult) -> Result<(), UploadError> {
	match result {
		EResult::k_EResultOK => Ok(()),
		error => Err(UploadError::Steam(error.into())),
	}
}

fn proceed(active: bool) -> Result<(), UploadError> {
	active.then_some(()).ok_or(UploadError::Cancelled)
}

pub fn accept(field: &'static str, accepted: bool) -> Result<(), UploadError> {
	accepted.then_some(()).ok_or(UploadError::InvalidField(field))
}

pub fn steam_path(path: &Path) -> Result<CString, UploadError> {
	Ok(CString::new(path.to_string_lossy().as_bytes())?)
}

pub fn read_text(buffer: &[c_char]) -> String {
	unsafe { CStr::from_ptr(buffer.as_ptr()) }.to_string_lossy().into_owned()
}

fn now_in_milliseconds() -> u128 {
	SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_millis()).unwrap_or(0)
}

fn is_stale(cloud_file_name: &str, now: u128) -> bool {
	let mut parts = cloud_file_name.split('/');
	parts.next() == Some(CLOUD_FOLDER)
		&& parts
			.next()
			.and_then(|timestamp| timestamp.parse::<u128>().ok())
			.is_some_and(|timestamp| timestamp + STALE_AFTER_MILLISECONDS < now)
}

fn cloud_file_name(source: &Path) -> String {
	let timestamp = now_in_milliseconds();
	let file_name = source.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
	format!("{CLOUD_FOLDER}/{timestamp}/{file_name}")
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn only_our_own_old_cloud_files_are_stale() {
		let name = cloud_file_name(Path::new("My Addon.vpk"));
		let now = now_in_milliseconds();
		assert!(name.ends_with("/my addon.vpk"));
		assert!(!is_stale(&name, now));
		assert!(is_stale(&name, now + STALE_AFTER_MILLISECONDS + 1));
		assert!(!is_stale("other/1/addon.vpk", now));
		assert!(!is_stale("l4d2publisher/notes.txt", now));
		assert!(!is_stale("addon.vpk", now));
	}
}
