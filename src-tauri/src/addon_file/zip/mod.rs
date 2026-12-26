use std::{
	collections::hash_map::RandomState,
	hash::{BuildHasher, Hasher},
};

use super::AddonError;

mod read;

mod write;
pub use write::pack;

#[cfg(test)]
mod tests;

pub const SIGNATURE: &[u8; 4] = b"PK\x03\x04";
const DIRECTORY_SIGNATURE: &[u8; 4] = b"PK\x01\x02";
const END_SIGNATURE: &[u8; 4] = b"PK\x05\x06";
const STORED: u16 = 0;

const CONTENT_FOLDERS: [&str; 7] = ["elements", "maps", "models", "particles", "sound", "scripts", "materials"];

pub fn content_folder<'a>(paths: impl Iterator<Item = &'a str> + Clone) -> Result<&'static str, AddonError> {
	let is_used = |folder: &&str| {
		paths
			.clone()
			.any(|path| path.split_once('/').is_some_and(|(top, _)| top.eq_ignore_ascii_case(folder)))
	};
	CONTENT_FOLDERS
		.into_iter()
		.find(is_used)
		.ok_or_else(|| AddonError::NoContentFolder(CONTENT_FOLDERS.join(", ")))
}

pub fn cloud_name(content_folder: &str) -> String {
	let random = || RandomState::new().build_hasher().finish();
	let id = format!("{:016x}{:016x}", random(), random());
	format!("{content_folder}/{}-{}-{}-{}-{}.zip", &id[..8], &id[8..12], &id[12..16], &id[16..20], &id[20..])
}
