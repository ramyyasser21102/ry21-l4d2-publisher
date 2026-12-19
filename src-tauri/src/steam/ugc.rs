use std::{ffi::CString, mem::MaybeUninit, ptr};

use steamworks::sys::{self, EItemUpdateStatus, EWorkshopFileType, ISteamUGC};

use super::remote_storage::{accept, check, read_text, steam_path, ItemChanges, Published, SteamSession, SteamTags, UploadError, UploadStep};
use crate::game;

pub struct ItemDetails {
	pub title: String,
	pub tags: Vec<String>,
}

pub struct ItemQuery {
	pub ugc: *mut ISteamUGC,
	pub handle: sys::UGCQueryHandle_t,
}
impl Drop for ItemQuery {
	fn drop(&mut self) {
		unsafe { sys::SteamAPI_ISteamUGC_ReleaseQueryUGCRequest(self.ugc, self.handle) };
	}
}

impl SteamSession {
	pub fn query_item(&self, mut id: u64) -> Result<ItemQuery, UploadError> {
		let ugc = self.ugc()?;
		let query = ItemQuery {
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
		Ok(query)
	}

	pub fn item_details(&self, id: u64) -> Result<ItemDetails, UploadError> {
		let query = self.query_item(id)?;
		let mut details = MaybeUninit::<sys::SteamUGCDetails_t>::zeroed();
		let found = unsafe { sys::SteamAPI_ISteamUGC_GetQueryUGCResult(query.ugc, query.handle, 0, details.as_mut_ptr()) };
		found.then_some(()).ok_or(UploadError::NoResponse)?;
		let details = unsafe { details.assume_init() };
		check(details.m_eResult)?;
		accept("id", details.m_nConsumerAppID == game().app_id.0)?;
		Ok(ItemDetails {
			title: read_text(&details.m_rgchTitle),
			tags: read_text(&details.m_rgchTags).split(',').map(str::to_owned).collect(),
		})
	}

	pub fn create_item(&self) -> Result<u64, UploadError> {
		let file_type = EWorkshopFileType::k_EWorkshopFileTypeCommunity;
		let call = unsafe { sys::SteamAPI_ISteamUGC_CreateItem(self.ugc()?, game().app_id.0, file_type) };
		let result: sys::CreateItemResult_t = self.wait_for(call, sys::CreateItemResult_t_k_iCallback as i32)?;
		check(result.m_eResult)?;
		Ok(result.m_nPublishedFileId)
	}

	pub fn update_item(&self, id: u64, changes: &ItemChanges, on_step: &dyn Fn(UploadStep) -> bool) -> Result<Published, UploadError> {
		let title = changes.title.map(CString::new).transpose()?;
		let description = changes.description.map(CString::new).transpose()?;
		let change_note = changes.change_note.map(CString::new).transpose()?;
		let tags = changes.tags.map(SteamTags::new).transpose()?;
		let content = changes.content.map(steam_path).transpose()?;
		let preview = changes.preview.map(steam_path).transpose()?;

		let ugc = self.ugc()?;
		let (update, call) = unsafe {
			let update = sys::SteamAPI_ISteamUGC_StartItemUpdate(ugc, game().app_id.0, id);
			if let Some(content) = &content {
				accept("file", sys::SteamAPI_ISteamUGC_SetItemContent(ugc, update, content.as_ptr()))?;
			}
			if let Some(preview) = &preview {
				accept("preview", sys::SteamAPI_ISteamUGC_SetItemPreview(ugc, update, preview.as_ptr()))?;
			}
			if let Some(title) = &title {
				accept("title", sys::SteamAPI_ISteamUGC_SetItemTitle(ugc, update, title.as_ptr()))?;
			}
			if let Some(description) = &description {
				accept("description", sys::SteamAPI_ISteamUGC_SetItemDescription(ugc, update, description.as_ptr()))?;
			}
			if let Some(visibility) = changes.visibility {
				accept("visibility", sys::SteamAPI_ISteamUGC_SetItemVisibility(ugc, update, visibility.into()))?;
			}
			if let Some(mut tags) = tags {
				accept("tags", sys::SteamAPI_ISteamUGC_SetItemTags(ugc, update, &tags.as_steam_array(), false))?;
			}
			let change_note = change_note.as_ref().map_or(ptr::null(), |note| note.as_ptr());
			(update, sys::SteamAPI_ISteamUGC_SubmitItemUpdate(ugc, update, change_note))
		};

		let mut last_sent = None;
		let mut is_committing = false;
		let mut report_progress = || {
			let (mut sent, mut total) = (0, 0);
			match unsafe { sys::SteamAPI_ISteamUGC_GetItemUpdateProgress(ugc, update, &mut sent, &mut total) } {
				EItemUpdateStatus::k_EItemUpdateStatusUploadingContent if total > 0 && last_sent != Some(sent) => {
					last_sent = Some(sent);
					on_step(UploadStep::Uploading(sent as f64 / total as f64));
				}
				EItemUpdateStatus::k_EItemUpdateStatusCommittingChanges if !is_committing => {
					is_committing = true;
					on_step(UploadStep::Committing);
				}
				_ => {}
			}
		};
		let result: sys::SubmitItemUpdateResult_t =
			self.wait_while(call, sys::SubmitItemUpdateResult_t_k_iCallback as i32, &mut report_progress)?;
		check(result.m_eResult)?;
		Ok(Published {
			needs_legal_agreement: result.m_bUserNeedsToAcceptWorkshopLegalAgreement,
			..Published::unchanged(id)
		})
	}

	pub fn delete_item(&self, id: u64) -> Result<(), UploadError> {
		let call = unsafe { sys::SteamAPI_ISteamUGC_DeleteItem(self.ugc()?, id) };
		let result: sys::DeleteItemResult_t = self.wait_for(call, sys::DeleteItemResult_t_k_iCallback as i32)?;
		check(result.m_eResult)
	}
}
