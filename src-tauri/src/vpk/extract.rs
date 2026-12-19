use std::{
	fs::{self, File},
	io::{BufWriter, ErrorKind, Write},
	path::{Path, PathBuf},
	sync::atomic::{AtomicUsize, Ordering},
};

use crate::transactions::Transaction;

use super::{VPKEntry, VPKError, VPKFile};

use lazy_static::lazy_static;
use rayon::{
	iter::{IntoParallelRefIterator, ParallelIterator},
	ThreadPool,
};
use serde::{Deserialize, Serialize};

lazy_static! {
	pub static ref THREAD_POOL: ThreadPool = thread_pool!();
}

const SAFE_TO_OPEN: &[&str] = &[
	"ain", "ani", "bsp", "cfg", "jpeg", "jpg", "lst", "mdl", "mp3", "nav", "nut", "ogg", "pcf", "phy", "png", "res", "tga", "ttf", "txt", "vcd",
	"vmt", "vtf", "vtx", "vvd", "wav",
];

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ExtractionOverwriteMode {
	Overwrite,
	#[default]
	Recycle,
	Delete,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ExtractDestination {
	#[default]
	Temp,
	Downloads,
	Addons,
	/// path/to/addon/*
	Directory(PathBuf),
	/// path/to/addon/addon_name_123456790/*
	NamedDirectory(PathBuf),
}
impl ExtractDestination {
	fn path<S: AsRef<str>>(self, extracted_name: S) -> PathBuf {
		use ExtractDestination::*;

		let push_extracted_name = |mut path: PathBuf| {
			path.push(extracted_name.as_ref());
			Some(path)
		};

		match self {
			Temp => None,

			Directory(path) => Some(path),

			Addons => app_data!().game_dir().map(|mut path| {
				path.push("left4dead2");
				path.push("addons");
				path.push(extracted_name.as_ref());
				path
			}),

			Downloads => app_data!().downloads_dir().to_owned().and_then(push_extracted_name),

			NamedDirectory(path) => push_extracted_name(path),
		}
		.unwrap_or_else(|| push_extracted_name(app_data!().temp_dir().to_owned()).unwrap())
	}
}

fn numbered_neighbours(path: &Path) -> impl Iterator<Item = PathBuf> + '_ {
	let name = path.file_name().unwrap().to_string_lossy();
	(1u32..).map(move |number| path.with_file_name(format!("{name} ({number})")))
}

fn create_neighbour(path: &Path) -> Result<PathBuf, VPKError> {
	if let Some(folder) = path.parent() {
		fs::create_dir_all(folder)?;
	}
	for neighbour in numbered_neighbours(path) {
		match fs::create_dir(&neighbour) {
			Ok(()) => return Ok(neighbour),
			Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
			Err(error) => return Err(error.into()),
		}
	}
	Err(VPKError::IOError)
}

pub(super) fn clear_existing(path: PathBuf, mode: &ExtractionOverwriteMode) -> PathBuf {
	if path.exists() {
		let success = match mode {
			ExtractionOverwriteMode::Overwrite => true,
			ExtractionOverwriteMode::Recycle => trash::delete(&path).is_ok(),
			ExtractionOverwriteMode::Delete => fs::remove_dir_all(&path).is_ok(),
		};
		if !success {
			return numbered_neighbours(&path).find(|numbered| !numbered.exists()).unwrap();
		}
	}
	path
}

impl VPKFile {
	fn unpack_entry(&self, entry: &VPKEntry, destination: &Path) -> Result<PathBuf, VPKError> {
		let path = destination.join(&entry.path);
		if !path.starts_with(destination) {
			return Err(VPKError::FormatError);
		}
		if let Some(folder) = path.parent() {
			fs::create_dir_all(folder)?;
		}

		let mut output = BufWriter::new(File::create(&path)?);
		self.copy_entry(entry, &mut output)?;
		output.flush()?;
		Ok(path)
	}

	pub fn unpack(&self, destination: &Path, on_progress: &(dyn Fn(f64) -> bool + Sync)) -> Result<(), VPKError> {
		let entries = self.entries.as_ref().expect("Expected entries to be read by this point");
		let total = entries.len() as f64;
		let done = AtomicUsize::new(0);

		fs::create_dir_all(destination)?;
		THREAD_POOL.install(|| {
			entries.par_iter().try_for_each(|(_, entry)| {
				self.unpack_entry(entry, destination)?;
				let done = done.fetch_add(1, Ordering::AcqRel) + 1;
				on_progress(done as f64 / total).then_some(()).ok_or(VPKError::Cancelled)
			})
		})
	}

	pub(super) fn unpack_replacing(
		&self,
		path: PathBuf,
		mode: &ExtractionOverwriteMode,
		on_progress: &(dyn Fn(f64) -> bool + Sync),
	) -> Result<PathBuf, VPKError> {
		if path.exists() && matches!(mode, ExtractionOverwriteMode::Overwrite) {
			return self.unpack(&path, on_progress).map(|_| path);
		}

		let unpacked = create_neighbour(&path)?;
		if let Err(error) = self.unpack(&unpacked, on_progress) {
			fs::remove_dir_all(&unpacked).ok();
			return Err(error);
		}
		let destination = clear_existing(path, mode);
		Ok(if fs::rename(&unpacked, &destination).is_ok() { destination } else { unpacked })
	}

	pub fn extract(&mut self, destination: ExtractDestination, transaction: &Transaction, open_after_extract: bool) -> Result<PathBuf, VPKError> {
		let result = self.entries().map(|_| ()).and_then(|_| {
			let on_progress = |progress| {
				let active = !transaction.aborted();
				if active {
					transaction.progress(progress);
				}
				active
			};
			if let ExtractDestination::Directory(path) = destination {
				return self.unpack(&path, &on_progress).map(|_| path);
			}
			let mode = app_data!().settings.read().extract_overwrite_mode.clone();
			self.unpack_replacing(destination.path(&self.extracted_name), &mode, &on_progress)
		});
		finish(&result, transaction);
		if let (Ok(destination), true) = (&result, open_after_extract) {
			crate::path::open(destination);
		}
		result
	}

	pub fn extract_entry(&self, entry_path: &str, transaction: &Transaction) -> Result<PathBuf, VPKError> {
		let destination = app_data!().temp_dir().join(&self.extracted_name);
		let result = self
			.entries
			.as_ref()
			.expect("Expected entries to be read by this point")
			.get(entry_path)
			.ok_or(VPKError::EntryNotFound)
			.and_then(|entry| self.unpack_entry(entry, &destination));
		finish(&result, transaction);
		if let Ok(path) = &result {
			if SAFE_TO_OPEN.iter().any(|extension| crate::path::has_extension(path, extension)) {
				crate::path::open(path);
			} else {
				crate::path::open_file_location(path);
			}
		}
		result
	}
}

fn finish(result: &Result<PathBuf, VPKError>, transaction: &Transaction) {
	if transaction.aborted() {
		return;
	}
	match result {
		Ok(path) => transaction.finished(path.to_owned()),
		Err(error) => transaction.error(error.to_string(), turbonone!()),
	}
}

#[tauri::command]
pub fn extract_vpk(vpk_path: PathBuf, dest: ExtractDestination) -> Option<u32> {
	let mut vpk = VPKFile::open(vpk_path).ok()?;

	let transaction = transaction!();
	let id = transaction.id;

	rayon::spawn(move || {
		vpk.extract(dest, &transaction, true).ok();
	});

	Some(id)
}
