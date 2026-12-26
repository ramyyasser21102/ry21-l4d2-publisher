use std::{
	fs::File,
	io::{BufWriter, Seek, SeekFrom, Write},
	path::Path,
};

use byteorder::{LittleEndian, WriteBytesExt};

use super::{
	super::{
		files::{copy_hashed, files_to_pack},
		AddonError,
	},
	DIRECTORY_SIGNATURE, END_SIGNATURE, SIGNATURE, STORED,
};

const VERSION_MADE_BY: u16 = 20;
const VERSION_NEEDED: u16 = 10;
const DIRECTORY_ONLY_FIELDS: [u8; 10] = [0; 10];
const COMMENT: &[u8; 32] = b"XZP1 0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";

struct PackedFile {
	name: String,
	crc: u32,
	offset: u32,
	size: u32,
}
impl PackedFile {
	fn write_shared_fields(&self, output: &mut impl Write) -> Result<(), AddonError> {
		output.write_u16::<LittleEndian>(VERSION_NEEDED)?;
		output.write_u16::<LittleEndian>(0)?;
		output.write_u16::<LittleEndian>(STORED)?;
		output.write_u32::<LittleEndian>(0)?;
		output.write_u32::<LittleEndian>(self.crc)?;
		output.write_u32::<LittleEndian>(self.size)?;
		output.write_u32::<LittleEndian>(self.size)?;
		output.write_u16::<LittleEndian>(u16::try_from(self.name.len()).map_err(|_| AddonError::UnsupportedName(self.name.clone()))?)?;
		output.write_u16::<LittleEndian>(0)?;
		Ok(())
	}

	fn write_header(&self, output: &mut impl Write) -> Result<(), AddonError> {
		output.write_all(SIGNATURE)?;
		self.write_shared_fields(output)?;
		output.write_all(self.name.as_bytes())?;
		Ok(())
	}

	fn write_directory_entry(&self, output: &mut impl Write) -> Result<(), AddonError> {
		output.write_all(DIRECTORY_SIGNATURE)?;
		output.write_u16::<LittleEndian>(VERSION_MADE_BY)?;
		self.write_shared_fields(output)?;
		output.write_all(&DIRECTORY_ONLY_FIELDS)?;
		output.write_u32::<LittleEndian>(self.offset)?;
		output.write_all(self.name.as_bytes())?;
		Ok(())
	}
}

fn position(output: &mut impl Seek) -> Result<u32, AddonError> {
	u32::try_from(output.stream_position()?).map_err(|_| AddonError::TooLarge)
}

pub fn pack(source: &Path, destination: &Path, ignored: &[String], on_progress: &dyn Fn(f64) -> bool) -> Result<(), AddonError> {
	let files = files_to_pack(source, ignored)?;
	let count = u16::try_from(files.len()).map_err(|_| AddonError::TooLarge)?;
	let mut total = 0;
	for file in files.values() {
		total += file.metadata()?.len();
	}

	let mut output = BufWriter::new(File::create(destination)?);
	let mut packed = Vec::with_capacity(files.len());
	let mut written = 0;
	for (path, file) in files {
		let mut entry = PackedFile {
			name: path.replace('/', "\\"),
			crc: 0,
			offset: position(&mut output)?,
			size: 0,
		};
		entry.write_header(&mut output)?;
		let start = written;
		let hasher = copy_hashed(&file, &mut output, &mut |length| {
			written += length;
			on_progress(written as f64 / total as f64)
		})?;
		entry.crc = hasher.finalize();
		entry.size = u32::try_from(written - start).map_err(|_| AddonError::TooLarge)?;

		output.seek(SeekFrom::Start(entry.offset as u64))?;
		entry.write_header(&mut output)?;
		output.seek(SeekFrom::End(0))?;
		packed.push(entry);
	}

	let directory_start = position(&mut output)?;
	for entry in &packed {
		entry.write_directory_entry(&mut output)?;
	}
	let directory_length = position(&mut output)? - directory_start;

	output.write_all(END_SIGNATURE)?;
	output.write_u32::<LittleEndian>(0)?;
	output.write_u16::<LittleEndian>(count)?;
	output.write_u16::<LittleEndian>(count)?;
	output.write_u32::<LittleEndian>(directory_length)?;
	output.write_u32::<LittleEndian>(directory_start)?;
	output.write_u16::<LittleEndian>(COMMENT.len() as u16)?;
	output.write_all(COMMENT)?;
	output.flush()?;
	Ok(())
}
