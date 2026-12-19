use std::{
	collections::BTreeMap,
	fs::File,
	io::{BufWriter, Read, Seek, SeekFrom, Write},
	path::{Path, PathBuf},
};

use byteorder::{LittleEndian, WriteBytesExt};
use path_slash::PathExt;
use walkdir::WalkDir;

use super::{ignore, VPKError, EMPTY_TEXT, ENTRY_END, STORED_IN_SAME_FILE, VPK_SIGNATURE};

const HEADER_LENGTH: u64 = 12;
const ENTRY_LENGTH: u64 = 18;
const CHUNK_SIZE: usize = 1024 * 1024;

struct EntryName<'a> {
	extension: &'a str,
	folder: &'a str,
	stem: &'a str,
}
impl<'a> EntryName<'a> {
	fn parse(path: &'a str) -> Result<Self, VPKError> {
		let (folder, name) = path.rsplit_once('/').unwrap_or((EMPTY_TEXT, path));
		let (stem, extension) = name.rsplit_once('.').unwrap_or((name, EMPTY_TEXT));
		if stem.is_empty() || extension.is_empty() {
			return Err(VPKError::UnsupportedName(path.to_owned()));
		}
		Ok(Self { extension, folder, stem })
	}
}

struct PackedFile {
	crc: u32,
	offset: u32,
	length: u32,
}

type Tree<'a, T> = BTreeMap<&'a str, BTreeMap<&'a str, BTreeMap<&'a str, T>>>;

pub fn files_to_pack(source: &Path, ignored: &[String]) -> Result<BTreeMap<String, PathBuf>, VPKError> {
	let mut files = BTreeMap::new();
	for entry in WalkDir::new(source) {
		let entry = entry.map_err(std::io::Error::from)?;
		if !entry.file_type().is_file() {
			continue;
		}

		let relative = entry.path().strip_prefix(source).map_err(|_| VPKError::IOError)?;
		let original = relative
			.to_slash()
			.ok_or_else(|| VPKError::UnsupportedName(relative.to_string_lossy().into_owned()))?;
		let path = original.to_lowercase();
		if [original.as_ref(), path.as_str()]
			.iter()
			.any(|path| !ignore::filter_default_ignored(path) || ignore::is_ignored(path, ignored))
		{
			continue;
		}
		if files.insert(path.clone(), entry.into_path()).is_some() {
			return Err(VPKError::DuplicateName(path));
		}
	}
	Ok(files)
}

pub fn pack(source: &Path, destination: &Path, ignored: &[String], on_progress: &dyn Fn(f64) -> bool) -> Result<(), VPKError> {
	let files = files_to_pack(source, ignored)?;

	let mut tree: Tree<&Path> = BTreeMap::new();
	let mut total = 0;
	for (path, file) in &files {
		let name = EntryName::parse(path)?;
		total += file.metadata()?.len();
		tree.entry(name.extension).or_default().entry(name.folder).or_default().insert(name.stem, file);
	}

	let tree_length = tree_length(&tree);
	let data_start = HEADER_LENGTH + u32::try_from(tree_length).map_err(|_| VPKError::TooLarge)? as u64;

	let mut output = BufWriter::new(File::create(destination)?);
	output.seek(SeekFrom::Start(data_start))?;

	let mut written = 0;
	let mut chunk = vec![0; CHUNK_SIZE];
	let mut store = |source: &Path| {
		let mut input = File::open(source)?;
		let mut hasher = crc32fast::Hasher::new();
		let offset = written;
		loop {
			let length = input.read(&mut chunk)?;
			if length == 0 {
				break;
			}
			hasher.update(&chunk[..length]);
			output.write_all(&chunk[..length])?;
			written += length as u64;
			if !on_progress(written as f64 / total as f64) {
				return Err(VPKError::Cancelled);
			}
		}
		Ok(PackedFile {
			crc: hasher.finalize(),
			offset: u32::try_from(offset).map_err(|_| VPKError::TooLarge)?,
			length: u32::try_from(written - offset).map_err(|_| VPKError::TooLarge)?,
		})
	};

	let mut stored: Tree<PackedFile> = BTreeMap::new();
	for (extension, folders) in tree {
		for (folder, names) in folders {
			for (stem, file) in names {
				stored.entry(extension).or_default().entry(folder).or_default().insert(stem, store(file)?);
			}
		}
	}

	output.seek(SeekFrom::Start(0))?;
	output.write_u32::<LittleEndian>(VPK_SIGNATURE)?;
	output.write_u32::<LittleEndian>(1)?;
	output.write_u32::<LittleEndian>(tree_length as u32)?;
	write_tree(&mut output, &stored)?;
	output.flush()?;
	Ok(())
}

fn tree_length<T>(tree: &Tree<T>) -> u64 {
	let text_length = |text: &str| text.len() as u64 + 1;
	let mut length = 1;
	for (extension, folders) in tree {
		length += text_length(extension) + 1;
		for (folder, names) in folders {
			length += text_length(folder) + 1;
			for stem in names.keys() {
				length += text_length(stem) + ENTRY_LENGTH;
			}
		}
	}
	length
}

fn write_tree(output: &mut impl Write, tree: &Tree<PackedFile>) -> std::io::Result<()> {
	for (extension, folders) in tree {
		write_text(output, extension)?;
		for (folder, names) in folders {
			write_text(output, folder)?;
			for (stem, file) in names {
				write_text(output, stem)?;
				output.write_u32::<LittleEndian>(file.crc)?;
				output.write_u16::<LittleEndian>(0)?;
				output.write_u16::<LittleEndian>(STORED_IN_SAME_FILE)?;
				output.write_u32::<LittleEndian>(file.offset)?;
				output.write_u32::<LittleEndian>(file.length)?;
				output.write_u16::<LittleEndian>(ENTRY_END)?;
			}
			write_text(output, "")?;
		}
		write_text(output, "")?;
	}
	write_text(output, "")
}

fn write_text(output: &mut impl Write, text: &str) -> std::io::Result<()> {
	output.write_all(text.as_bytes())?;
	output.write_u8(0)
}
