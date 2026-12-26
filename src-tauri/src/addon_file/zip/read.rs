use std::{
	collections::HashMap,
	fs::File,
	io::{BufReader, Read, Seek, SeekFrom},
};

use byteorder::{LittleEndian, ReadBytesExt};

use crate::decode_text;

use super::{
	super::{entry_path::is_unsafe_entry_path, AddonEntry, AddonError, AddonFile},
	DIRECTORY_SIGNATURE, END_SIGNATURE, SIGNATURE, STORED,
};

const HEADER_LENGTH: u64 = 30;
const NAME_LENGTH_OFFSET: u64 = 26;
const END_LENGTH: u64 = 22;
const LONGEST_COMMENT: u64 = u16::MAX as u64;

struct DirectoryEntry {
	name: Vec<u8>,
	method: u16,
	crc: u32,
	stored_size: u32,
	header_start: u32,
}
impl DirectoryEntry {
	fn read(directory: &mut &[u8]) -> std::io::Result<Self> {
		let mut signature = [0; 4];
		directory.read_exact(&mut signature)?;
		if &signature != DIRECTORY_SIGNATURE {
			return Err(std::io::ErrorKind::InvalidData.into());
		}
		skip(directory, 6)?;
		let method = directory.read_u16::<LittleEndian>()?;
		skip(directory, 4)?;
		let crc = directory.read_u32::<LittleEndian>()?;
		let stored_size = directory.read_u32::<LittleEndian>()?;
		skip(directory, 4)?;
		let name_length = directory.read_u16::<LittleEndian>()?;
		let extra_length = directory.read_u16::<LittleEndian>()?;
		let comment_length = directory.read_u16::<LittleEndian>()?;
		skip(directory, 8)?;
		let header_start = directory.read_u32::<LittleEndian>()?;
		let mut name = vec![0; name_length as usize];
		directory.read_exact(&mut name)?;
		skip(directory, extra_length as usize + comment_length as usize)?;
		Ok(Self {
			name,
			method,
			crc,
			stored_size,
			header_start,
		})
	}
}

fn skip(bytes: &mut &[u8], length: usize) -> std::io::Result<()> {
	*bytes = bytes.get(length..).ok_or(std::io::ErrorKind::UnexpectedEof)?;
	Ok(())
}

fn read_directory(file: &mut (impl Read + Seek), file_length: u64) -> Result<(u16, Vec<u8>), AddonError> {
	let end_start = file_length.saturating_sub(END_LENGTH + LONGEST_COMMENT);
	file.seek(SeekFrom::Start(end_start))?;
	let mut end = Vec::new();
	file.read_to_end(&mut end)?;
	let position = end
		.windows(END_LENGTH as usize)
		.rposition(|bytes| bytes.starts_with(END_SIGNATURE))
		.ok_or(AddonError::FormatError)?;

	let mut fields = &end[position + 10..];
	let count = fields.read_u16::<LittleEndian>()?;
	let length = fields.read_u32::<LittleEndian>()? as u64;
	let start = fields.read_u32::<LittleEndian>()? as u64;
	if start + length > end_start + position as u64 {
		return Err(AddonError::FormatError);
	}

	file.seek(SeekFrom::Start(start))?;
	let mut directory = vec![0; length as usize];
	file.read_exact(&mut directory)?;
	Ok((count, directory))
}

fn content_start(file: &mut (impl Read + Seek), header_start: u64) -> std::io::Result<u64> {
	file.seek(SeekFrom::Start(header_start))?;
	let mut header = [0; HEADER_LENGTH as usize];
	file.read_exact(&mut header)?;
	if !header.starts_with(SIGNATURE) {
		return Err(std::io::ErrorKind::InvalidData.into());
	}
	let mut lengths = &header[NAME_LENGTH_OFFSET as usize..];
	let name_length = lengths.read_u16::<LittleEndian>()? as u64;
	let extra_length = lengths.read_u16::<LittleEndian>()? as u64;
	Ok(header_start + HEADER_LENGTH + name_length + extra_length)
}

impl AddonFile {
	pub(in crate::addon_file) fn read_zip_entries(&self) -> Result<HashMap<String, AddonEntry>, AddonError> {
		let mut file = BufReader::new(File::open(&self.path)?);
		let file_length = file.get_ref().metadata()?.len();
		let (count, directory) = read_directory(&mut file, file_length)?;

		let mut entries = HashMap::new();
		let mut directory = directory.as_slice();
		for _ in 0..count {
			let entry = DirectoryEntry::read(&mut directory).map_err(|_| AddonError::FormatError)?;
			let path = decode_text(&entry.name).replace('\\', "/");
			if path.ends_with('/') {
				continue;
			}
			if entry.method != STORED {
				return Err(AddonError::Compressed);
			}
			if is_unsafe_entry_path(&path) {
				eprintln!("Illegal ZIP entry: {}", path);
				continue;
			}

			let offset = content_start(&mut file, entry.header_start as u64).map_err(|_| AddonError::FormatError)?;
			let size = entry.stored_size as u64;
			if offset + size > file_length {
				return Err(AddonError::FormatError);
			}
			entries.insert(
				path.clone(),
				AddonEntry {
					path,
					size,
					crc: entry.crc,
					offset,
					preload: Vec::new(),
				},
			);
		}
		Ok(entries)
	}
}
