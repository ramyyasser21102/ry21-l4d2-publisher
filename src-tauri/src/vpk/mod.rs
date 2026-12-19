use std::{
	collections::HashMap,
	fmt::Display,
	fs::File,
	path::{Path, PathBuf},
	time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use steamworks::PublishedFileId;
use thiserror::Error;

use crate::{game_addons::GameAddons, main_thread_forbidden};

mod addon_info;

pub mod ignore;

pub mod extract;
pub use extract::*;

pub mod read;

pub mod write;
pub use write::{files_to_pack, pack};

pub mod preview;

#[cfg(test)]
mod tests;

const VPK_SIGNATURE: u32 = 0x55AA1234;
const STORED_IN_SAME_FILE: u16 = 0x7FFF;
const ENTRY_END: u16 = 0xFFFF;
const EMPTY_TEXT: &str = " ";

pub const ADDON_INFO: &str = "addoninfo.txt";

const CONTENT_TYPES: &[&str] = &[
	"Campaign",
	"Map",
	"Survivor",
	"BossInfected",
	"CommonInfected",
	"WeaponModel",
	"Weapon",
	"Skin",
	"Prop",
	"Prefab",
	"Sound",
	"Music",
	"Spray",
	"BackgroundMovie",
	"Script",
];

#[derive(Debug, Clone, Serialize, Error)]
pub enum VPKError {
	IOError,
	FormatError,
	InvalidHeader,
	MultiPart,
	EntryNotFound,
	UnsupportedName(String),
	DuplicateName(String),
	TooLarge,
	Cancelled,
}
impl Display for VPKError {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		use VPKError::*;
		match self {
			IOError => write!(f, "ERR_IO_ERROR"),
			FormatError => write!(f, "ERR_VPK_FORMAT_ERROR"),
			InvalidHeader => write!(f, "ERR_VPK_INVALID_HEADER"),
			MultiPart => write!(f, "ERR_VPK_MULTI_PART"),
			EntryNotFound => write!(f, "ERR_VPK_ENTRY_NOT_FOUND"),
			UnsupportedName(path) => write!(f, "ERR_VPK_UNSUPPORTED_NAME:{path}"),
			DuplicateName(path) => write!(f, "ERR_DUPLICATE_ENTRIES:{path}"),
			TooLarge => write!(f, "ERR_VPK_TOO_LARGE"),
			Cancelled => write!(f, "ERR_CANCELLED"),
		}
	}
}
impl From<std::io::Error> for VPKError {
	fn from(_: std::io::Error) -> Self {
		Self::IOError
	}
}

#[derive(Debug, Clone, Serialize)]
pub struct VPKMetadata {
	pub title: String,
	#[serde(rename = "type")]
	pub addon_type: Option<String>,
}
impl VPKMetadata {
	fn from_addon_info(text: &str, fallback_title: String) -> Self {
		let mut info = addon_info::parse(text);
		let addon_type = CONTENT_TYPES
			.iter()
			.find(|name| {
				info.get(&format!("addoncontent_{}", name.to_lowercase()))
					.is_some_and(|value| !value.is_empty() && value != "0")
			})
			.map(|name| name.to_string());

		Self {
			title: info.remove("addontitle").filter(|title| !title.trim().is_empty()).unwrap_or(fallback_title),
			addon_type,
		}
	}
}

#[derive(Debug, Clone, Serialize)]
pub struct VPKEntry {
	pub path: String,
	pub size: u64,
	pub crc: u32,

	#[serde(skip)]
	pub offset: u64,
	#[serde(skip)]
	pub preload: Vec<u8>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VPKFile {
	#[serde(serialize_with = "serde_canonicalize")]
	pub path: PathBuf,
	pub size: u64,

	pub id: Option<PublishedFileId>,

	#[serde(flatten)]
	pub metadata: Option<VPKMetadata>,

	pub entries: Option<HashMap<String, VPKEntry>>,

	pub extracted_name: String,

	#[serde(skip)]
	pub modified: Option<u64>,
}
impl PartialEq for VPKFile {
	fn eq(&self, other: &Self) -> bool {
		self.path == other.path
	}
}
impl Eq for VPKFile {}
impl PartialOrd for VPKFile {
	fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
		Some(self.cmp(other))
	}
}
impl Ord for VPKFile {
	fn cmp(&self, other: &Self) -> std::cmp::Ordering {
		self.modified.cmp(&other.modified).reverse()
	}
}

impl VPKFile {
	pub fn open<P: AsRef<Path>>(path: P) -> Result<VPKFile, VPKError> {
		main_thread_forbidden!();

		let path = path.as_ref();
		let mut file = File::open(path)?;
		read::read_header(&mut file)?;

		let mut vpk = VPKFile {
			path: path.to_owned(),
			size: file.metadata()?.len(),
			id: GameAddons::get_ws_id(file_stem(path)),
			metadata: None,
			entries: None,
			extracted_name: String::new(),
			modified: None,
		};
		vpk.compute_extracted_name();
		Ok(vpk)
	}

	pub fn set_ws_id(&mut self, id: PublishedFileId) {
		self.id = Some(id);
		self.compute_extracted_name();
	}

	fn compute_extracted_name(&mut self) {
		let name = match &self.metadata {
			Some(metadata) => metadata.title.to_lowercase(),
			None => file_stem(&self.path).to_lowercase(),
		};
		let mut words: Vec<String> = name
			.split(|char: char| !char.is_alphanumeric())
			.filter(|word| !word.is_empty())
			.map(str::to_owned)
			.collect();

		if let Some(id) = self.id {
			let id = id.0.to_string();
			if words.last() != Some(&id) {
				words.push(id);
			}
		}

		self.extracted_name = if words.is_empty() {
			let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_secs()).unwrap_or(0);
			format!("l4d2publisher_extracted_{seconds}")
		} else {
			words.join("_")
		};
	}
}

fn file_stem(path: &Path) -> String {
	path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

fn serde_canonicalize<S>(path: &PathBuf, serializer: S) -> Result<S::Ok, S::Error>
where
	S: serde::Serializer,
{
	match dunce::canonicalize(path) {
		Ok(path) => path.serialize(serializer),
		Err(_) => path.serialize(serializer),
	}
}
