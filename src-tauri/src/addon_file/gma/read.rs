use std::{
	collections::HashMap,
	fs::File,
	io::{BufRead, BufReader, Read},
};

use serde::Deserialize;

use crate::decode_text;

use super::{
	super::{entry_path::is_unsafe_entry_path, AddonEntry, AddonError, AddonFile, AddonMetadata},
	compressed, SIGNATURE, VERSION,
};

const MAX_TEXT_BYTES: u64 = 1024 * 1024;

#[derive(Default, Deserialize)]
struct EmbeddedDescription {
	#[serde(rename = "type")]
	addon_type: Option<String>,
}

struct GmaReader {
	input: BufReader<Box<dyn Read>>,
	position: u64,
	length: u64,
}
impl GmaReader {
	fn open(addon: &AddonFile) -> Result<Self, AddonError> {
		let (input, length): (Box<dyn Read>, u64) = if addon.is_compressed {
			let (reader, length) = compressed::open(&addon.path)?;
			(Box::new(reader), length)
		} else {
			let file = File::open(&addon.path)?;
			let length = file.metadata()?.len();
			(Box::new(file), length)
		};
		Ok(Self {
			input: BufReader::new(input),
			position: 0,
			length,
		})
	}

	fn text(&mut self) -> Result<String, AddonError> {
		let mut text = Vec::new();
		(&mut self.input).take(MAX_TEXT_BYTES).read_until(0, &mut text)?;
		self.position += text.len() as u64;
		match text.pop() {
			Some(0) => Ok(decode_text(&text)),
			_ => Err(AddonError::FormatError),
		}
	}

	fn bytes<const LENGTH: usize>(&mut self) -> Result<[u8; LENGTH], AddonError> {
		let mut bytes = [0; LENGTH];
		self.input.read_exact(&mut bytes).map_err(|_| AddonError::FormatError)?;
		self.position += LENGTH as u64;
		Ok(bytes)
	}

	fn u32(&mut self) -> Result<u32, AddonError> {
		self.bytes().map(u32::from_le_bytes)
	}
}

impl AddonFile {
	fn open_gma(&self) -> Result<(GmaReader, AddonMetadata), AddonError> {
		let mut reader = GmaReader::open(self)?;
		reader.bytes::<{ SIGNATURE.len() }>()?;
		let [version] = reader.bytes()?;
		if version > VERSION {
			return Err(AddonError::FormatError);
		}
		let _steam_id_and_timestamp: [u8; 16] = reader.bytes()?;
		if version > 1 {
			while !reader.text()?.is_empty() {}
		}

		let title = reader.text()?;
		let description: EmbeddedDescription = serde_json::from_str(&reader.text()?).unwrap_or_default();
		let _author = reader.text()?;
		let _addon_version = reader.u32()?;

		let metadata = AddonMetadata {
			title,
			addon_type: description.addon_type,
		};
		Ok((reader, metadata))
	}

	pub(in crate::addon_file) fn read_gma_metadata(&self) -> Result<AddonMetadata, AddonError> {
		self.open_gma().map(|(_, metadata)| metadata)
	}

	pub(in crate::addon_file) fn read_gma_entries(&self) -> Result<HashMap<String, AddonEntry>, AddonError> {
		let (mut reader, _) = self.open_gma()?;

		let mut entries = HashMap::new();
		let mut data_length = 0u64;
		while reader.u32()? != 0 {
			let path = reader.text()?;
			let size = u64::from_le_bytes(reader.bytes()?);
			let crc = reader.u32()?;
			let offset = data_length;
			data_length = data_length.checked_add(size).ok_or(AddonError::FormatError)?;

			if is_unsafe_entry_path(&path) {
				eprintln!("Illegal GMA entry: {}", path);
				continue;
			}
			entries.insert(
				path.clone(),
				AddonEntry {
					path,
					size,
					crc,
					offset,
					preload: Vec::new(),
				},
			);
		}

		let data_start = reader.position;
		let data_end = data_start.checked_add(data_length).ok_or(AddonError::FormatError)?;
		if data_end > reader.length {
			return Err(AddonError::FormatError);
		}
		for entry in entries.values_mut() {
			entry.offset += data_start;
		}
		Ok(entries)
	}
}
