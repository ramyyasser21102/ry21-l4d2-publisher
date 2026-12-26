use std::{
	collections::HashMap,
	fmt::Display,
	fs::File,
	io::{BufReader, Read, Seek, SeekFrom, Write},
	path::{Path, PathBuf},
	time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use steamworks::PublishedFileId;
use thiserror::Error;

use crate::{game_addons::GameAddons, path::has_extension};

mod entry_path;

pub mod extract;
pub use extract::*;

mod files;
pub use files::files_to_pack;

pub mod gma;
pub mod ignore;
pub mod preview;
pub mod vpk;
pub mod zip;

#[cfg(test)]
pub(crate) mod tests;

#[derive(Debug, Clone, Serialize, Error)]
pub enum AddonError {
	IOError,
	FormatError,
	InvalidHeader,
	MultiPart,
	EntryNotFound,
	UnsupportedName(String),
	DuplicateName(String),
	NotAllowed(Vec<String>),
	InvalidAddonJson(String),
	NoContentFolder(String),
	Compressed,
	TooLarge,
	Cancelled,
}
impl Display for AddonError {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		use AddonError::*;
		match self {
			IOError => write!(f, "ERR_IO_ERROR"),
			FormatError => write!(f, "ERR_VPK_FORMAT_ERROR"),
			InvalidHeader => write!(f, "ERR_VPK_INVALID_HEADER"),
			MultiPart => write!(f, "ERR_VPK_MULTI_PART"),
			EntryNotFound => write!(f, "ERR_VPK_ENTRY_NOT_FOUND"),
			UnsupportedName(path) => write!(f, "ERR_VPK_UNSUPPORTED_NAME:{path}"),
			DuplicateName(path) => write!(f, "ERR_DUPLICATE_ENTRIES:{path}"),
			NotAllowed(paths) => write!(f, "ERR_FILES_NOT_ALLOWED:{}", paths.join(", ")),
			InvalidAddonJson(reason) => write!(f, "ERR_ADDON_JSON:{reason}"),
			NoContentFolder(folders) => write!(f, "ERR_NO_CONTENT_FOLDER:{folders}"),
			Compressed => write!(f, "ERR_ZIP_COMPRESSED"),
			TooLarge => write!(f, "ERR_VPK_TOO_LARGE"),
			Cancelled => write!(f, "ERR_CANCELLED"),
		}
	}
}
impl From<std::io::Error> for AddonError {
	fn from(_: std::io::Error) -> Self {
		Self::IOError
	}
}

#[derive(Debug, Clone, Serialize)]
pub struct AddonMetadata {
	pub title: String,
	#[serde(rename = "type")]
	pub addon_type: Option<String>,
}
#[derive(Debug, Clone, Serialize)]
pub struct AddonEntry {
	pub path: String,
	pub size: u64,
	pub crc: u32,

	#[serde(skip)]
	pub offset: u64,
	#[serde(skip)]
	pub preload: Vec<u8>,
}

const COMPRESSED_GMA_ENDING: &str = "_legacy.bin";

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
	Vpk,
	Gma,
	Zip,
}
impl Format {
	pub fn is_addon_file(self, path: &Path) -> bool {
		let is_compressed = || path.to_string_lossy().ends_with(COMPRESSED_GMA_ENDING);
		path.is_file() && (has_extension(path, self.extension()) || (matches!(self, Self::Gma) && is_compressed()))
	}

	pub fn extension(self) -> &'static str {
		match self {
			Self::Vpk => "vpk",
			Self::Gma => "gma",
			Self::Zip => "zip",
		}
	}

	fn of(file: &mut File) -> Result<Self, AddonError> {
		let mut signature = [0; gma::SIGNATURE.len()];
		file.read_exact(&mut signature).map_err(|_| AddonError::InvalidHeader)?;
		if &signature == gma::SIGNATURE {
			return Ok(Self::Gma);
		}
		if &signature == zip::SIGNATURE {
			return Ok(Self::Zip);
		}
		file.rewind()?;
		vpk::read_header(file)?;
		Ok(Self::Vpk)
	}
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddonFile {
	#[serde(skip)]
	format: Format,
	#[serde(skip)]
	is_compressed: bool,

	#[serde(serialize_with = "serde_canonicalize")]
	pub path: PathBuf,
	pub size: u64,

	pub id: Option<PublishedFileId>,

	#[serde(flatten)]
	pub metadata: Option<AddonMetadata>,

	pub entries: Option<HashMap<String, AddonEntry>>,

	pub extracted_name: String,

	#[serde(skip)]
	pub modified: Option<u64>,
}

enum Content<'a> {
	Original(&'a Path),
	Unpacked(gma::Unpacked),
}
impl std::ops::Deref for Content<'_> {
	type Target = Path;
	fn deref(&self) -> &Path {
		match self {
			Self::Original(path) => path,
			Self::Unpacked(path) => path,
		}
	}
}

impl AddonFile {
	pub fn open<P: AsRef<Path>>(path: P) -> Result<AddonFile, AddonError> {
		main_thread_forbidden!();

		let path = path.as_ref();
		let mut file = File::open(path)?;
		let (format, is_compressed) = match Format::of(&mut file) {
			Ok(format) => (format, false),
			Err(_) if gma::is_compressed_gma(path) => (Format::Gma, true),
			Err(error) => return Err(error),
		};

		let mut vpk = AddonFile {
			format,
			is_compressed,
			path: path.to_owned(),
			size: file.metadata()?.len(),
			id: GameAddons::workshop_id(path),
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

	fn content(&self) -> Result<Content<'_>, AddonError> {
		Ok(if self.is_compressed {
			Content::Unpacked(gma::Unpacked::create(&self.path)?)
		} else {
			Content::Original(&self.path)
		})
	}

	fn copy_entry(content: &Path, entry: &AddonEntry, output: &mut impl Write) -> Result<(), AddonError> {
		output.write_all(&entry.preload)?;

		let length = entry.size - entry.preload.len() as u64;
		let mut file = BufReader::new(File::open(content)?);
		file.seek(SeekFrom::Start(entry.offset))?;
		if std::io::copy(&mut file.take(length), output)? != length {
			return Err(AddonError::FormatError);
		}
		Ok(())
	}

	pub fn metadata(&mut self) -> Result<&AddonMetadata, AddonError> {
		main_thread_forbidden!();

		if self.metadata.is_none() {
			let mut metadata = match self.format {
				Format::Vpk => self.read_addon_info()?,
				Format::Gma => self.read_gma_metadata()?,
				Format::Zip => AddonMetadata { title: String::new(), addon_type: None },
			};
			if metadata.title.trim().is_empty() {
				metadata.title = self.id.map_or_else(|| file_stem(&self.path), |id| id.0.to_string());
			}
			self.metadata = Some(metadata);
			self.compute_extracted_name();
		}
		Ok(self.metadata.as_ref().unwrap())
	}

	pub fn entries(&mut self) -> Result<&HashMap<String, AddonEntry>, AddonError> {
		main_thread_forbidden!();

		if self.entries.is_none() {
			self.entries = Some(match self.format {
				Format::Vpk => self.read_tree()?,
				Format::Gma => self.read_gma_entries()?,
				Format::Zip => self.read_zip_entries()?,
			});
			self.metadata()?;
		}
		Ok(self.entries.as_ref().unwrap())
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
			format!("workshop_publisher_extracted_{seconds}")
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
