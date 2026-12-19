use std::{
	collections::BTreeMap,
	fs::File,
	io::{Read, Write},
	path::{Path, PathBuf},
};

use path_slash::PathExt;
use walkdir::WalkDir;

use super::{ignore, AddonError};

const CHUNK_SIZE: usize = 1024 * 1024;

pub fn files_to_pack(source: &Path, ignored: &[String]) -> Result<BTreeMap<String, PathBuf>, AddonError> {
	let mut files = BTreeMap::new();
	for entry in WalkDir::new(source) {
		let entry = entry.map_err(std::io::Error::from)?;
		if !entry.file_type().is_file() {
			continue;
		}

		let relative = entry.path().strip_prefix(source).map_err(|_| AddonError::IOError)?;
		let original = relative
			.to_slash()
			.ok_or_else(|| AddonError::UnsupportedName(relative.to_string_lossy().into_owned()))?;
		let path = original.to_lowercase();
		if [original.as_ref(), path.as_str()]
			.iter()
			.any(|path| !ignore::filter_default_ignored(path) || ignore::is_ignored(path, ignored))
		{
			continue;
		}
		if files.insert(path.clone(), entry.into_path()).is_some() {
			return Err(AddonError::DuplicateName(path));
		}
	}
	Ok(files)
}

pub(super) fn copy_hashed(
	source: &Path,
	output: &mut impl Write,
	on_copied: &mut dyn FnMut(u64) -> bool,
) -> Result<crc32fast::Hasher, AddonError> {
	let mut input = File::open(source)?;
	let mut hasher = crc32fast::Hasher::new();
	let mut chunk = vec![0; CHUNK_SIZE];
	loop {
		let length = input.read(&mut chunk)?;
		if length == 0 {
			return Ok(hasher);
		}
		hasher.update(&chunk[..length]);
		output.write_all(&chunk[..length])?;
		if !on_copied(length as u64) {
			return Err(AddonError::Cancelled);
		}
	}
}
