use std::{
	collections::HashMap,
	fs::File,
	io::{Read, Seek, SeekFrom},
};

use byteorder::{LittleEndian, ReadBytesExt};

use crate::decode_text;

use super::{
	super::{entry_path::is_unsafe_entry_path, AddonEntry, AddonError, AddonFile, AddonMetadata},
	addon_info, ADDON_INFO, CONTENT_TYPES, EMPTY_TEXT, ENTRY_END, STORED_IN_SAME_FILE, VPK_SIGNATURE,
};

pub struct Header {
	tree_length: u32,
	length: u64,
}

pub fn read_header(file: &mut File) -> Result<Header, AddonError> {
	let signature = file.read_u32::<LittleEndian>().map_err(|_| AddonError::InvalidHeader)?;
	if signature != VPK_SIGNATURE {
		return Err(AddonError::InvalidHeader);
	}

	let mut read_field = || file.read_u32::<LittleEndian>().map_err(|_| AddonError::FormatError);
	let length = match read_field()? {
		1 => 12,
		2 => 28,
		_ => return Err(AddonError::FormatError),
	};
	Ok(Header {
		tree_length: read_field()?,
		length,
	})
}

struct TreeReader<'a>(&'a [u8]);
impl<'a> TreeReader<'a> {
	fn text(&mut self) -> Result<&'a [u8], AddonError> {
		let end = self.0.iter().position(|byte| *byte == 0).ok_or(AddonError::FormatError)?;
		let text = &self.0[..end];
		self.0 = &self.0[end + 1..];
		Ok(text)
	}

	fn bytes(&mut self, length: usize) -> Result<&'a [u8], AddonError> {
		if length > self.0.len() {
			return Err(AddonError::FormatError);
		}
		let (bytes, rest) = self.0.split_at(length);
		self.0 = rest;
		Ok(bytes)
	}

	fn u16(&mut self) -> Result<u16, AddonError> {
		self.0.read_u16::<LittleEndian>().map_err(|_| AddonError::FormatError)
	}

	fn u32(&mut self) -> Result<u32, AddonError> {
		self.0.read_u32::<LittleEndian>().map_err(|_| AddonError::FormatError)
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

impl AddonFile {
	pub(in crate::addon_file) fn read_tree(&self) -> Result<HashMap<String, AddonEntry>, AddonError> {
		let mut file = File::open(&self.path)?;
		let file_length = file.metadata()?.len();
		let header = read_header(&mut file)?;

		let data_start = header.length + header.tree_length as u64;
		if data_start > file_length {
			return Err(AddonError::FormatError);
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
						return Err(AddonError::FormatError);
					}
					let preload = tree.bytes(preload_length as usize)?.to_vec();

					if length > 0 && archive != STORED_IN_SAME_FILE {
						return Err(AddonError::MultiPart);
					}
					if length > 0 && offset + length > file_length {
						return Err(AddonError::FormatError);
					}

					let path = entry_path(folder, name, extension);
					if is_unsafe_entry_path(&path) {
						eprintln!("Illegal VPK entry: {}", path);
						continue;
					}
					entries.insert(
						path.clone(),
						AddonEntry {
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
	pub(in crate::addon_file) fn read_addon_info(&self) -> Result<AddonMetadata, AddonError> {
		let tree;
		let entries = match &self.entries {
			Some(entries) => entries,
			None => {
				tree = self.read_tree()?;
				&tree
			}
		};

		let mut text = Vec::new();
		if let Some(entry) = entries.values().find(|entry| entry.path.eq_ignore_ascii_case(ADDON_INFO)) {
			Self::copy_entry(&self.path, entry, &mut text)?;
		}

		let mut info = addon_info::parse(&decode_text(&text));
		let addon_type = CONTENT_TYPES
			.iter()
			.find(|name| {
				info.get(&format!("addoncontent_{}", name.to_lowercase()))
					.is_some_and(|value| !value.is_empty() && value != "0")
			})
			.map(|name| name.to_string());

		Ok(AddonMetadata {
			title: info.remove("addontitle").unwrap_or_default(),
			addon_type,
		})
	}
}
