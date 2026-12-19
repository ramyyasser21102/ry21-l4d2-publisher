use std::{
	collections::BTreeMap,
	fs::{self, File},
	io::{BufWriter, ErrorKind, Seek, SeekFrom, Write},
	path::{Path, PathBuf},
};

use byteorder::{LittleEndian, WriteBytesExt};
use serde::Deserialize;

use crate::{appdata::now_in_seconds, decode_text, NTStringWriter};

use super::{
	super::{
		files::{self, copy_hashed},
		AddonError,
	},
	whitelist::is_allowed,
	Description, SIGNATURE, VERSION,
};

const ADDON_DESCRIPTION_FILES: &[&str] = &["addon.json", "addon.txt", "addon.jpg"];
const MAX_REPORTED_FILES: usize = 10;

struct PackedFile<'a> {
	path: &'a str,
	size: u64,
	hasher: crc32fast::Hasher,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct AddonJson {
	ignore: Vec<String>,
}
impl AddonJson {
	fn read(folder: &Path) -> Result<Self, AddonError> {
		match fs::read(folder.join("addon.json")) {
			Ok(content) => serde_json::from_str(&decode_text(&content)).map_err(|error| AddonError::InvalidAddonJson(error.to_string())),
			Err(error) if error.kind() == ErrorKind::NotFound => Ok(Self::default()),
			Err(error) => Err(error.into()),
		}
	}
}

pub fn check_allowed(paths: impl Iterator<Item = String>) -> Result<(), AddonError> {
	let refused: Vec<String> = paths.filter(|path| !is_allowed(path)).take(MAX_REPORTED_FILES).collect();
	refused.is_empty().then_some(()).ok_or(AddonError::NotAllowed(refused))
}

pub fn files_to_pack(source: &Path, ignored: &[String]) -> Result<BTreeMap<String, PathBuf>, AddonError> {
	let ignored = [ignored, &AddonJson::read(source)?.ignore].concat();
	let mut files = files::files_to_pack(source, &ignored)?;
	files.retain(|path, _| !ADDON_DESCRIPTION_FILES.contains(&path.as_str()));
	check_allowed(files.keys().cloned())?;
	Ok(files)
}

fn header(description: &Description, created: u64, files: &[PackedFile]) -> std::io::Result<Vec<u8>> {
	let mut header = SIGNATURE.to_vec();
	header.write_u8(VERSION)?;
	header.write_u64::<LittleEndian>(0)?;
	header.write_u64::<LittleEndian>(created)?;
	header.write_nt_string("")?;
	header.write_nt_string(description.title.replace('\0', ""))?;
	header.write_nt_string(
		serde_json::json!({ "description": "Description", "type": description.addon_type, "tags": description.tags }).to_string(),
	)?;
	header.write_nt_string("Author Name")?;
	header.write_i32::<LittleEndian>(1)?;
	for (number, file) in (1..).zip(files) {
		header.write_u32::<LittleEndian>(number)?;
		header.write_nt_string(file.path)?;
		header.write_u64::<LittleEndian>(file.size)?;
		header.write_u32::<LittleEndian>(file.hasher.clone().finalize())?;
	}
	header.write_u32::<LittleEndian>(0)?;
	Ok(header)
}

pub fn pack(
	source: &Path,
	destination: &Path,
	description: &Description,
	ignored: &[String],
	on_progress: &dyn Fn(f64) -> bool,
) -> Result<(), AddonError> {
	let files = files_to_pack(source, ignored)?;
	let total = files.values().map(|file| Ok(file.metadata()?.len())).sum::<std::io::Result<u64>>()?;
	let created = now_in_seconds();

	let mut packed: Vec<PackedFile> = files
		.keys()
		.map(|path| PackedFile {
			path,
			size: 0,
			hasher: crc32fast::Hasher::new(),
		})
		.collect();

	let mut output = BufWriter::new(File::create(destination)?);
	output.write_all(&header(description, created, &packed)?)?;

	let mut written = 0;
	for (file, source) in packed.iter_mut().zip(files.values()) {
		file.hasher = copy_hashed(source, &mut output, &mut |length| {
			file.size += length;
			written += length;
			on_progress(written as f64 / total as f64)
		})?;
	}

	let header = header(description, created, &packed)?;
	let mut package = crc32fast::Hasher::new();
	package.update(&header);
	for file in &packed {
		package.combine(&file.hasher);
	}
	output.write_u32::<LittleEndian>(package.finalize())?;
	output.seek(SeekFrom::Start(0))?;
	output.write_all(&header)?;
	output.flush()?;
	Ok(())
}
