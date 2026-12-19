use std::{
	fs::{self, File},
	io::{BufReader, Read, Seek},
	path::{Path, PathBuf},
	sync::atomic::{AtomicU32, Ordering},
};

use lzma_rust2::LzmaReader;

use super::{super::AddonError, SIGNATURE};

const HEADER_BYTES: usize = 13;
const SIZE_OFFSET: usize = 5;
const MAX_UNPACKED_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const MEMORY_LIMIT_KB: u32 = 256 * 1024;

pub fn open(path: &Path) -> Result<(impl Read, u64), AddonError> {
	let mut file = BufReader::new(File::open(path)?);
	let mut header = [0; HEADER_BYTES];
	file.read_exact(&mut header).map_err(|_| AddonError::InvalidHeader)?;
	let size = u64::from_le_bytes(header[SIZE_OFFSET..].try_into().map_err(|_| AddonError::InvalidHeader)?);
	if size > MAX_UNPACKED_BYTES {
		return Err(AddonError::FormatError);
	}

	file.rewind()?;
	let reader = LzmaReader::new_mem_limit(file, MEMORY_LIMIT_KB, None).map_err(|_| AddonError::FormatError)?;
	Ok((reader, size))
}

pub fn is_compressed_gma(path: &Path) -> bool {
	let mut signature = [0; SIGNATURE.len()];
	open(path).is_ok_and(|(mut reader, _)| reader.read_exact(&mut signature).is_ok() && &signature == SIGNATURE)
}

pub struct Unpacked(PathBuf);
impl Unpacked {
	pub fn create(source: &Path) -> Result<Self, AddonError> {
		static NEXT: AtomicU32 = AtomicU32::new(0);
		let (mut reader, size) = open(source)?;
		let folder = app_data!().temp_dir().join("unpacked");
		fs::create_dir_all(&folder)?;
		let unpacked = Self(folder.join(format!("{}_{}.gma", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))));

		let written = std::io::copy(&mut reader, &mut File::create(&unpacked.0)?).map_err(|_| AddonError::FormatError)?;
		(written == size).then_some(unpacked).ok_or(AddonError::FormatError)
	}
}
impl std::ops::Deref for Unpacked {
	type Target = Path;
	fn deref(&self) -> &Path {
		&self.0
	}
}
impl Drop for Unpacked {
	fn drop(&mut self) {
		fs::remove_file(&self.0).ok();
	}
}
