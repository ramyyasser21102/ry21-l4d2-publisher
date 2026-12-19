use std::{
	collections::HashMap,
	fs::File,
	io::{BufReader, Read, Seek, SeekFrom, Write},
};

use byteorder::{LittleEndian, ReadBytesExt};

use crate::{decode_text, main_thread_forbidden};

use super::{VPKEntry, VPKError, VPKFile, VPKMetadata, ADDON_INFO, EMPTY_TEXT, ENTRY_END, STORED_IN_SAME_FILE, VPK_SIGNATURE};

fn is_unsafe_entry_path(path: &str) -> bool {
	if path.is_empty() {
		return true;
	}
	if path.bytes().any(|b| b == 0 || b == b':' || b == b'\\') {
		return true;
	}
	if path.starts_with('/') {
		return true;
	}
	for segment in path.split('/') {
		if segment.is_empty() || segment == "." || segment == ".." || segment != segment.trim() {
			return true;
		}
	}
	false
}

pub(super) struct Header {
	tree_length: u32,
	length: u64,
}

pub(super) fn read_header(file: &mut File) -> Result<Header, VPKError> {
	let signature = file.read_u32::<LittleEndian>().map_err(|_| VPKError::InvalidHeader)?;
	if signature != VPK_SIGNATURE {
		return Err(VPKError::InvalidHeader);
	}

	let mut read_field = || file.read_u32::<LittleEndian>().map_err(|_| VPKError::FormatError);
	let length = match read_field()? {
		1 => 12,
		2 => 28,
		_ => return Err(VPKError::FormatError),
	};
	Ok(Header {
		tree_length: read_field()?,
		length,
	})
}

struct TreeReader<'a>(&'a [u8]);
impl<'a> TreeReader<'a> {
	fn text(&mut self) -> Result<&'a [u8], VPKError> {
		let end = self.0.iter().position(|byte| *byte == 0).ok_or(VPKError::FormatError)?;
		let text = &self.0[..end];
		self.0 = &self.0[end + 1..];
		Ok(text)
	}

	fn bytes(&mut self, length: usize) -> Result<&'a [u8], VPKError> {
		if length > self.0.len() {
			return Err(VPKError::FormatError);
		}
		let (bytes, rest) = self.0.split_at(length);
		self.0 = rest;
		Ok(bytes)
	}

	fn u16(&mut self) -> Result<u16, VPKError> {
		self.0.read_u16::<LittleEndian>().map_err(|_| VPKError::FormatError)
	}

	fn u32(&mut self) -> Result<u32, VPKError> {
		self.0.read_u32::<LittleEndian>().map_err(|_| VPKError::FormatError)
	}
}

fn entry_path(folder: &[u8], name: &[u8], extension: &[u8]) -> String {
	let mut path = Vec::with_capacity(folder.len() + name.len() + extension.len() + 2);
	if folder != EMPTY_TEXT.as_bytes() {
		path.extend(folder);
		path.push(b'/');
	}
	path.extend(name);
	if extension != EMPTY_TEXT.as_bytes() {
		path.push(b'.');
		path.extend(extension);
	}
	decode_text(&path)
}

impl VPKFile {
	fn read_tree(&self) -> Result<HashMap<String, VPKEntry>, VPKError> {
		let mut file = File::open(&self.path)?;
		let file_length = file.metadata()?.len();
		let header = read_header(&mut file)?;

		let data_start = header.length + header.tree_length as u64;
		if data_start > file_length {
			return Err(VPKError::FormatError);
		}

		file.seek(SeekFrom::Start(header.length))?;
		let mut tree = vec![0; header.tree_length as usize];
		file.read_exact(&mut tree)?;

		let mut entries = HashMap::new();
		let mut tree = TreeReader(&tree);
		loop {
			let extension = tree.text()?;
			if extension.is_empty() {
				break;
			}
			loop {
				let folder = tree.text()?;
				if folder.is_empty() {
					break;
				}
				loop {
					let name = tree.text()?;
					if name.is_empty() {
						break;
					}

					let crc = tree.u32()?;
					let preload_length = tree.u16()?;
					let archive = tree.u16()?;
					let offset = data_start + tree.u32()? as u64;
					let length = tree.u32()? as u64;
					if tree.u16()? != ENTRY_END {
						return Err(VPKError::FormatError);
					}
					let preload = tree.bytes(preload_length as usize)?.to_vec();

					if length > 0 && archive != STORED_IN_SAME_FILE {
						return Err(VPKError::MultiPart);
					}
					if length > 0 && offset + length > file_length {
						return Err(VPKError::FormatError);
					}

					let path = entry_path(folder, name, extension);
					if is_unsafe_entry_path(&path) {
						eprintln!("Illegal VPK entry: {}", path);
						continue;
					}
					entries.insert(
						path.clone(),
						VPKEntry {
							path,
							size: preload.len() as u64 + length,
							crc,
							offset,
							preload,
						},
					);
				}
			}
		}
		Ok(entries)
	}

	pub(super) fn copy_entry(&self, entry: &VPKEntry, output: &mut impl Write) -> Result<(), VPKError> {
		output.write_all(&entry.preload)?;

		let length = entry.size - entry.preload.len() as u64;
		let mut file = BufReader::new(File::open(&self.path)?);
		file.seek(SeekFrom::Start(entry.offset))?;
		if std::io::copy(&mut file.take(length), output)? != length {
			return Err(VPKError::FormatError);
		}
		Ok(())
	}

	pub fn metadata(&mut self) -> Result<&VPKMetadata, VPKError> {
		main_thread_forbidden!();

		if self.metadata.is_none() {
			let tree;
			let entries = match &self.entries {
				Some(entries) => entries,
				None => {
					tree = self.read_tree()?;
					&tree
				}
			};

			let mut addon_info = Vec::new();
			if let Some(entry) = entries.values().find(|entry| entry.path.eq_ignore_ascii_case(ADDON_INFO)) {
				self.copy_entry(entry, &mut addon_info)?;
			}

			let fallback_title = self.id.map_or_else(|| super::file_stem(&self.path), |id| id.0.to_string());
			self.metadata = Some(VPKMetadata::from_addon_info(&decode_text(&addon_info), fallback_title));
			self.compute_extracted_name();
		}
		Ok(self.metadata.as_ref().unwrap())
	}

	pub fn entries(&mut self) -> Result<&HashMap<String, VPKEntry>, VPKError> {
		main_thread_forbidden!();

		if self.entries.is_none() {
			self.entries = Some(self.read_tree()?);
			self.metadata()?;
		}
		Ok(self.entries.as_ref().unwrap())
	}
}

#[cfg(test)]
mod tests {
	use super::is_unsafe_entry_path;

	#[test]
	fn rejects_absolute_unix() {
		assert!(is_unsafe_entry_path("/etc/passwd"));
		assert!(is_unsafe_entry_path("/"));
	}

	#[test]
	fn rejects_absolute_windows_root() {
		assert!(is_unsafe_entry_path(
			"\\Program Files (x86)\\Steam\\steamapps\\common\\Left 4 Dead 2\\left4dead2\\lua\\bin\\evil.dll"
		));
		assert!(is_unsafe_entry_path("\\evil.dll"));
	}

	#[test]
	fn rejects_embedded_backslash() {
		assert!(is_unsafe_entry_path(
			"Program Files (x86)\\Steam\\steamapps\\common\\Left 4 Dead 2\\left4dead2\\lua\\bin\\haha.dll"
		));
		assert!(is_unsafe_entry_path("lua\\autorun\\evil.lua"));
		assert!(is_unsafe_entry_path("foo\\bar"));
	}

	#[test]
	fn rejects_segment_whitespace() {
		assert!(is_unsafe_entry_path(" Files (x86)/Steam/foo"));
		assert!(is_unsafe_entry_path("lua/ autorun/foo.lua"));
		assert!(is_unsafe_entry_path("lua/autorun /foo.lua"));
		assert!(is_unsafe_entry_path("\tfoo/bar"));
	}

	#[test]
	fn rejects_drive_letter() {
		assert!(is_unsafe_entry_path("C:\\evil.dll"));
		assert!(is_unsafe_entry_path("c:evil.dll"));
		assert!(is_unsafe_entry_path("file.txt:stream"));
	}

	#[test]
	fn rejects_unc_and_long_paths() {
		assert!(is_unsafe_entry_path("\\\\server\\share\\evil"));
		assert!(is_unsafe_entry_path("\\\\?\\C:\\evil"));
	}

	#[test]
	fn rejects_parent_traversal() {
		assert!(is_unsafe_entry_path("../etc/passwd"));
		assert!(is_unsafe_entry_path("..\\evil.dll"));
		assert!(is_unsafe_entry_path("foo/../../bar"));
		assert!(is_unsafe_entry_path("foo\\..\\bar"));
		assert!(is_unsafe_entry_path(".."));
	}

	#[test]
	fn rejects_current_dir_segments() {
		assert!(is_unsafe_entry_path("./foo"));
		assert!(is_unsafe_entry_path("foo/./bar"));
		assert!(is_unsafe_entry_path("."));
	}

	#[test]
	fn rejects_empty_or_null() {
		assert!(is_unsafe_entry_path(""));
		assert!(is_unsafe_entry_path("foo\0bar"));
		assert!(is_unsafe_entry_path("foo//bar"));
	}

	#[test]
	fn accepts_normal_entries() {
		assert!(!is_unsafe_entry_path("lua/autorun/foo.lua"));
		assert!(!is_unsafe_entry_path("materials/models/foo.vmt"));
		assert!(!is_unsafe_entry_path("addon.json"));
		assert!(!is_unsafe_entry_path("foo..bar/baz"));
	}
}
