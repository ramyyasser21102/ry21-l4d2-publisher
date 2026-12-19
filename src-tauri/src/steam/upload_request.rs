use std::{collections::HashMap, path::PathBuf};

use serde::{Deserialize, Serialize};

use super::{publishing::PublishError, remote_storage::Visibility, showcase_images::ImageChanges};

const MAX_TITLE_BYTES: usize = 128;
const MAX_TEXT_BYTES: usize = 7999;

lazy_static! {
	pub static ref WORKSHOP_TAGS: Vec<String> =
		serde_json::from_str::<HashMap<String, Vec<String>>>(include_str!("../../../app/workshop-tags.json"))
			.unwrap()
			.into_values()
			.flatten()
			.collect();
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct UploadRequest {
	pub id: Option<u64>,
	pub path: Option<PathBuf>,
	pub preview: Option<PathBuf>,
	pub title: Option<String>,
	pub description: Option<String>,
	pub visibility: Option<Visibility>,
	pub tags: Option<Vec<String>>,
	pub changes: Option<String>,
	pub images: ImageChanges,
	pub ignore: Vec<String>,
	pub upscale: bool,
}
impl UploadRequest {
	pub fn validate(&self) -> Result<(), PublishError> {
		let is_new = self.id.is_none();
		let is_blank = |text: &Option<String>| text.as_ref().map_or(is_new, |text| text.trim().is_empty());

		if is_new && self.path.is_none() {
			return Err(PublishError::MissingField("path"));
		}
		if is_blank(&self.title) {
			return Err(PublishError::MissingField("title"));
		}
		if is_new && is_blank(&self.description) {
			return Err(PublishError::MissingField("description"));
		}
		if self.tags.as_ref().map_or(is_new, Vec::is_empty) {
			return Err(PublishError::MissingField("tags"));
		}
		if let Some(tag) = self.tags.iter().flatten().find(|tag| !WORKSHOP_TAGS.contains(tag)) {
			return Err(PublishError::UnknownTag(tag.to_owned()));
		}

		for (field, text, limit) in [
			("title", &self.title, MAX_TITLE_BYTES),
			("description", &self.description, MAX_TEXT_BYTES),
			("changes", &self.changes, MAX_TEXT_BYTES),
		] {
			if text.as_ref().is_some_and(|text| text.len() > limit) {
				return Err(PublishError::FieldTooLong(field));
			}
		}

		let has_changes = self.changes_item() || !self.images.is_empty();
		has_changes.then_some(()).ok_or(PublishError::NoChanges)
	}

	pub fn changes_item(&self) -> bool {
		self.path.is_some()
			|| self.preview.is_some()
			|| self.title.is_some()
			|| self.description.is_some()
			|| self.visibility.is_some()
			|| self.tags.is_some()
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn new_item() -> UploadRequest {
		UploadRequest {
			path: Some("addon".into()),
			title: Some("Title".into()),
			description: Some("Description".into()),
			tags: Some(vec!["Scripts".into()]),
			..Default::default()
		}
	}

	fn error(request: UploadRequest) -> String {
		request.validate().unwrap_err().to_string()
	}

	#[test]
	fn knows_every_workshop_tag() {
		assert_eq!(WORKSHOP_TAGS.len(), 50);
	}

	#[test]
	fn accepts_a_complete_new_item() {
		assert!(new_item().validate().is_ok());
	}

	#[test]
	fn new_items_need_path_title_description_and_tags() {
		assert_eq!(error(UploadRequest { path: None, ..new_item() }), "ERR_MISSING_FIELD:path");
		assert_eq!(error(UploadRequest { title: Some("  ".into()), ..new_item() }), "ERR_MISSING_FIELD:title");
		assert_eq!(error(UploadRequest { description: None, ..new_item() }), "ERR_MISSING_FIELD:description");
		assert_eq!(error(UploadRequest { tags: Some(vec![]), ..new_item() }), "ERR_MISSING_FIELD:tags");
	}

	#[test]
	fn updates_need_at_least_one_change() {
		let note_only = UploadRequest { id: Some(1), changes: Some("note".into()), ..Default::default() };
		assert_eq!(error(note_only.clone()), "ERR_NO_CHANGES");
		assert!(UploadRequest { title: Some("New".into()), ..note_only.clone() }.validate().is_ok());
		assert!(UploadRequest { preview: Some("icon.jpg".into()), ..note_only }.validate().is_ok());
	}

	#[test]
	fn images_alone_are_an_update() {
		let images = ImageChanges { add: vec!["new.png".into()], ..Default::default() };
		let request = UploadRequest { id: Some(1), images, ..Default::default() };
		assert!(request.validate().is_ok());
		assert!(!request.changes_item());
		assert!(UploadRequest { title: Some("New".into()), ..request }.changes_item());
	}

	#[test]
	fn updates_cannot_clear_the_title_or_tags() {
		let update = UploadRequest { id: Some(1), ..Default::default() };
		assert_eq!(error(UploadRequest { title: Some("".into()), ..update.clone() }), "ERR_MISSING_FIELD:title");
		assert_eq!(error(UploadRequest { tags: Some(vec![]), ..update }), "ERR_MISSING_FIELD:tags");
	}

	#[test]
	fn rejects_unknown_tags() {
		assert_eq!(error(UploadRequest { tags: Some(vec!["scripts".into()]), ..new_item() }), "ERR_UNKNOWN_TAG:scripts");
	}

	#[test]
	fn rejects_text_longer_than_steam_stores() {
		assert!(UploadRequest { title: Some("a".repeat(128)), ..new_item() }.validate().is_ok());
		assert_eq!(error(UploadRequest { title: Some("é".repeat(65)), ..new_item() }), "ERR_FIELD_TOO_LONG:title");
		assert_eq!(error(UploadRequest { description: Some("a".repeat(8000)), ..new_item() }), "ERR_FIELD_TOO_LONG:description");
		assert_eq!(error(UploadRequest { changes: Some("a".repeat(8000)), ..new_item() }), "ERR_FIELD_TOO_LONG:changes");
	}
}
