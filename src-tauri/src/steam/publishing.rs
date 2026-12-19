use std::{
	cell::RefCell,
	fs::{self, File},
	io::{BufRead, BufReader, Write},
	path::{Path, PathBuf},
	process::{Command, Stdio},
	time::{SystemTime, UNIX_EPOCH},
};

use image::{DynamicImage, GenericImageView, ImageError, ImageFormat};
use serde::{Deserialize, Serialize};
use steamworks::PublishedFileId;

use super::{
	remote_storage::{ItemChanges, NewItem, Published, SteamSession, UploadError, UploadStep, Visibility},
	upload_request::UploadRequest,
};
use crate::{
	vpk::{files_to_pack, pack, VPKEntry, VPKError, VPKFile, ADDON_INFO},
	Transaction,
};

pub const UPLOAD_PROCESS_ARGUMENT: &str = "upload-process";
const AUTHORING_TOOLS_APP_ID: u32 = 563;

#[derive(Debug)]
pub enum PublishError {
	MissingField(&'static str),
	FieldTooLong(&'static str),
	UnknownTag(String),
	NoChanges,
	NoEntries,
	MissingAddonInfo,
	InvalidContentPath,
	IconTooLarge,
	IconTooSmall,
	IconInvalidFormat,
	Cancelled,
	IOError(std::io::Error),
	ImageError(ImageError),
	VPK(VPKError),
	Upload(UploadError),
}
impl std::fmt::Display for PublishError {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		match self {
			PublishError::MissingField(field) => write!(f, "ERR_MISSING_FIELD:{field}"),
			PublishError::FieldTooLong(field) => write!(f, "ERR_FIELD_TOO_LONG:{field}"),
			PublishError::UnknownTag(tag) => write!(f, "ERR_UNKNOWN_TAG:{tag}"),
			PublishError::NoChanges => write!(f, "ERR_NO_CHANGES"),
			PublishError::NoEntries => write!(f, "ERR_NO_ENTRIES"),
			PublishError::MissingAddonInfo => write!(f, "ERR_NO_ADDON_INFO"),
			PublishError::InvalidContentPath => write!(f, "ERR_INVALID_CONTENT_PATH"),
			PublishError::IconTooLarge => write!(f, "ERR_ICON_TOO_LARGE"),
			PublishError::IconTooSmall => write!(f, "ERR_ICON_TOO_SMALL"),
			PublishError::IconInvalidFormat => write!(f, "ERR_ICON_INVALID_FORMAT"),
			PublishError::Cancelled => write!(f, "ERR_CANCELLED"),
			PublishError::IOError(error) => write!(f, "ERR_PATH_IO_ERROR:{error}"),
			PublishError::ImageError(error) => write!(f, "ERR_IMAGE_ERROR:{error}"),
			PublishError::VPK(error) => error.fmt(f),
			PublishError::Upload(error) => error.fmt(f),
		}
	}
}
impl Serialize for PublishError {
	fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
	where
		S: serde::Serializer,
	{
		serializer.serialize_str(&self.to_string())
	}
}
impl From<ImageError> for PublishError {
	fn from(error: ImageError) -> PublishError {
		PublishError::ImageError(error)
	}
}
impl From<std::io::Error> for PublishError {
	fn from(error: std::io::Error) -> PublishError {
		PublishError::IOError(error)
	}
}
impl From<VPKError> for PublishError {
	fn from(error: VPKError) -> PublishError {
		PublishError::VPK(error)
	}
}
impl From<UploadError> for PublishError {
	fn from(error: UploadError) -> PublishError {
		PublishError::Upload(error)
	}
}

const WORKSHOP_ICON_MAX_SIZE: u64 = 1048576;
const WORKSHOP_ICON_MIN_SIZE: u64 = 16;
const WORKSHOP_DEFAULT_ICON: &[u8] = include_bytes!("../../../public/img/default_icon.png");

pub struct WorkshopIcon {
	image: DynamicImage,
	path: PathBuf,
	format: ImageFormat,
}
impl WorkshopIcon {
	pub fn new<P: AsRef<Path>>(path: P) -> Result<WorkshopIcon, PublishError> {
		let path = path.as_ref();

		let len = path.metadata()?.len();
		if len > WORKSHOP_ICON_MAX_SIZE {
			return Err(PublishError::IconTooLarge);
		} else if len < WORKSHOP_ICON_MIN_SIZE {
			return Err(PublishError::IconTooSmall);
		}

		let file_extension = path.extension().and_then(|x| x.to_str()).unwrap_or("jpg").to_ascii_lowercase();
		let format = match file_extension.as_str() {
			"png" => ImageFormat::Png,
			"gif" => ImageFormat::Gif,
			"jpeg" | "jpg" => ImageFormat::Jpeg,
			_ => return Err(PublishError::IconInvalidFormat),
		};

		Ok(WorkshopIcon {
			image: image::load(BufReader::new(File::open(path)?), format)?,
			path: path.to_path_buf(),
			format,
		})
	}

	fn data_url(&self) -> std::io::Result<String> {
		let mime = match self.format {
			ImageFormat::Png => "png",
			ImageFormat::Gif => "gif",
			_ => "jpeg",
		};
		Ok(format!("data:image/{mime};base64,{}", base64::encode(fs::read(&self.path)?)))
	}

	fn can_upscale(&self) -> bool {
		let (width, height) = self.image.dimensions();
		!matches!(self.format, ImageFormat::Gif) && (width < 512 || height < 512 || width != height)
	}

	fn upscaled(&self, folder: &Path) -> Option<PathBuf> {
		let path = folder.join(self.path.file_name()?);
		self.image
			.resize_exact(512, 512, image::imageops::FilterType::CatmullRom)
			.save_with_format(&path, self.format)
			.ok()?;
		(path.metadata().ok()?.len() <= WORKSHOP_ICON_MAX_SIZE).then_some(path)
	}
}

struct Workspace(PathBuf);
impl Workspace {
	fn create() -> std::io::Result<Self> {
		let timestamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_millis()).unwrap_or(0);
		let path = app_data!().temp_dir().join(format!("upload_{}_{timestamp}", std::process::id()));
		fs::create_dir_all(&path)?;
		Ok(Self(path))
	}
}
impl Drop for Workspace {
	fn drop(&mut self) {
		fs::remove_dir_all(&self.0).ok();
	}
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UploadEvent {
	Status(String),
	Progress(f64),
	Published(Published),
	Failed(String),
}

fn addon_files(path: &Path, ignore: &[String]) -> Result<Vec<VPKEntry>, PublishError> {
	let mut files = if path.is_dir() {
		files_to_pack(path, ignore)?
			.into_iter()
			.map(|(entry_path, source)| {
				Ok(VPKEntry {
					path: entry_path,
					size: source.metadata()?.len(),
					crc: 0,
					offset: 0,
					preload: Vec::new(),
				})
			})
			.collect::<std::io::Result<Vec<_>>>()?
	} else if path.is_file() && crate::path::has_extension(path, "vpk") {
		VPKFile::open(path)?.entries()?.values().cloned().collect()
	} else {
		return Err(PublishError::InvalidContentPath);
	};

	if files.is_empty() {
		return Err(PublishError::NoEntries);
	}
	if !files.iter().any(|file| file.path.eq_ignore_ascii_case(ADDON_INFO)) {
		return Err(PublishError::MissingAddonInfo);
	}
	files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
	Ok(files)
}

fn package(path: &Path, ignore: &[String], workspace: &Workspace, report: &dyn Fn(UploadEvent) -> bool) -> Result<PathBuf, PublishError> {
	addon_files(path, ignore)?;
	if path.is_file() {
		return Ok(path.to_owned());
	}

	let name = fs::canonicalize(path)?.file_name().unwrap_or("addon".as_ref()).to_string_lossy().into_owned();
	let package = workspace.0.join(format!("{name}.vpk"));
	pack(path, &package, ignore, &|progress| report(UploadEvent::Progress(progress)))?;
	Ok(package)
}

fn preview(request: &UploadRequest, workspace: &Workspace) -> Result<Option<PathBuf>, PublishError> {
	match &request.preview {
		Some(path) => {
			let icon = WorkshopIcon::new(path)?;
			let upscaled = (request.upscale && icon.can_upscale()).then(|| icon.upscaled(&workspace.0)).flatten();
			Ok(Some(upscaled.unwrap_or(icon.path)))
		}
		None if request.id.is_none() => {
			let path = workspace.0.join("default_icon.png");
			fs::write(&path, WORKSHOP_DEFAULT_ICON)?;
			Ok(Some(path))
		}
		None => Ok(None),
	}
}

pub fn upload(request: &UploadRequest, report: &dyn Fn(UploadEvent) -> bool) -> Result<Published, PublishError> {
	let status = |name: &str| report(UploadEvent::Status(name.to_owned())).then_some(()).ok_or(PublishError::Cancelled);

	request.validate()?;
	for image in request.images.files() {
		WorkshopIcon::new(image)?;
	}
	let workspace = Workspace::create()?;

	if request.preview.is_some() {
		status("PUBLISH_PROCESSING_ICON")?;
	}
	let preview = preview(request, &workspace)?;

	if request.path.is_some() {
		status("PUBLISH_PACKING")?;
	}
	let vpk = request
		.path
		.as_deref()
		.map(|path| package(path, &request.ignore, &workspace, report))
		.transpose()?;

	status("PUBLISH_STARTING")?;
	let session = match request.id {
		Some(id) => SteamSession::connect_as_creator(id)?,
		None => SteamSession::connect(AUTHORING_TOOLS_APP_ID)?,
	};
	session.delete_stale_files();

	if request.changes_item() {
		status("PUBLISH_UPLOADING_CONTENT")?;
	}
	let on_step = |step| match step {
		UploadStep::Uploading(progress) => report(UploadEvent::Progress(progress)),
		UploadStep::Committing => report(UploadEvent::Status("PUBLISH_COMMITTING_CHANGES".to_owned())),
	};
	let mut published = match request.id {
		Some(id) if !request.changes_item() => Ok(Published {
			id,
			needs_legal_agreement: false,
			images_error: None,
		}),
		Some(id) => session.update(
			id,
			&ItemChanges {
				vpk: vpk.as_deref(),
				preview: preview.as_deref(),
				title: request.title.as_deref(),
				description: request.description.as_deref(),
				visibility: request.visibility,
				tags: request.tags.as_deref(),
				change_note: request.changes.as_deref(),
			},
			&on_step,
		),
		None => session.publish(
			&NewItem {
				vpk: vpk.as_deref().ok_or(PublishError::MissingField("path"))?,
				preview: preview.as_deref().ok_or(PublishError::MissingField("preview"))?,
				title: request.title.as_deref().unwrap_or_default(),
				description: request.description.as_deref().unwrap_or_default(),
				visibility: request.visibility.unwrap_or(Visibility::Private),
				tags: request.tags.as_deref().unwrap_or_default(),
			},
			&on_step,
		),
	}?;

	if !request.images.is_empty() {
		let change_note = request.changes.as_deref().filter(|_| !request.changes_item());
		let sent = status("PUBLISH_UPLOADING_IMAGES")
			.and_then(|_| Ok(session.change_showcase_images(published.id, &request.images, change_note)?));
		match sent {
			Err(error) if request.changes_item() => published.images_error = Some(error.to_string()),
			sent => sent?,
		}
	}

	if request.id.is_none() && status("PUBLISH_FINISHING").is_err() {
		session.delete(published.id)?;
		return Err(PublishError::Cancelled);
	}
	Ok(published)
}

pub fn run_upload_process() {
	let replies = RefCell::new(std::io::stdin().lock().lines());
	let next_line = || replies.borrow_mut().next().and_then(Result::ok);
	let send = |event: UploadEvent| {
		let mut stdout = std::io::stdout().lock();
		writeln!(stdout, "{}", json!(event)).and_then(|_| stdout.flush()).is_ok()
	};

	let Some(request) = next_line().and_then(|line| serde_json::from_str(&line).ok()) else {
		return;
	};
	send(match upload(&request, &|event| send(event) && next_line().is_some()) {
		Ok(published) => UploadEvent::Published(published),
		Err(error) => UploadEvent::Failed(error.to_string()),
	});
}

pub fn own_process(arguments: &[&str]) -> std::io::Result<Command> {
	let mut command = Command::new(std::env::current_exe()?);
	command.args(arguments);
	#[cfg(target_os = "windows")]
	{
		use std::os::windows::process::CommandExt;
		const CREATE_NO_WINDOW: u32 = 0x08000000;
		command.creation_flags(CREATE_NO_WINDOW);
	}
	Ok(command)
}

fn upload_in_own_process(request: &UploadRequest, transaction: &Transaction) -> Result<Published, String> {
	let io_error = |error: std::io::Error| PublishError::from(error).to_string();

	let mut command = own_process(&[UPLOAD_PROCESS_ARGUMENT]).map_err(io_error)?;
	let mut process = command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(io_error)?;
	let mut replies = process.stdin.take();
	let mut reply = |line: String, active: bool| {
		if !active {
			replies = None;
		}
		if let Some(replies) = &mut replies {
			writeln!(replies, "{line}").ok();
		}
	};
	reply(json!(request).to_string(), true);

	let mut outcome = Err("ERR_UNKNOWN".to_owned());
	for line in BufReader::new(process.stdout.take().unwrap()).split(b'\n').map_while(Result::ok) {
		let Ok(event) = serde_json::from_slice(&line) else { continue };
		let active = !transaction.aborted();
		match event {
			UploadEvent::Status(status) if active => {
				transaction.progress_reset();
				transaction.status(status);
			}
			UploadEvent::Progress(progress) if active => transaction.progress(progress),
			UploadEvent::Status(_) | UploadEvent::Progress(_) => {}
			UploadEvent::Published(published) => outcome = Ok(published),
			UploadEvent::Failed(error) => outcome = Err(error),
		}
		reply("continue".to_owned(), active);
	}
	process.wait().ok();
	outcome
}

#[tauri::command]
pub fn check_addon(path: PathBuf) -> Result<(Vec<VPKEntry>, u64), PublishError> {
	if !path.is_absolute() {
		return Err(PublishError::InvalidContentPath);
	}
	let ignore = app_data!().settings.read().ignore_globs.clone();
	let files = addon_files(&path, &ignore)?;
	let size = files.iter().map(|file| file.size).sum();
	Ok((files, size))
}

#[tauri::command]
pub fn publish(mut request: UploadRequest) -> u32 {
	let transaction = transaction!();
	let transaction_id = transaction.id;
	request.ignore = app_data!().settings.read().ignore_globs.clone();

	rayon::spawn(move || match upload_in_own_process(&request, &transaction) {
		Ok(published) => {
			if let Some(changes) = &request.changes {
				crate::change_notes::remember(PublishedFileId(published.id), changes);
			}
			if published.needs_legal_agreement {
				crate::path::open("https://steamcommunity.com/workshop/workshoplegalagreement");
			}
			crate::path::open(format!("https://steamcommunity.com/sharedfiles/filedetails/?id={}", published.id));

			if let Some(path) = request.path {
				app_data!().settings.write().my_workshop_local_paths.insert(PublishedFileId(published.id), path);
				ignore! { app_data!().settings.read().save() };
				app_data!().send();
			}
			if !transaction.aborted() {
				transaction.finished(published);
			}
		}
		Err(error) => {
			if !transaction.aborted() {
				transaction.error(error, turbonone!());
			}
		}
	});

	transaction_id
}

#[tauri::command]
pub fn verify_image(path: PathBuf) -> Result<String, PublishError> {
	Ok(WorkshopIcon::new(path)?.data_url()?)
}

#[tauri::command]
pub fn verify_icon(path: PathBuf) -> Result<(String, bool), Transaction> {
	WorkshopIcon::new(&path)
		.and_then(|icon| Ok((icon.data_url()?, icon.can_upscale())))
		.map_err(|error| {
			let transaction = transaction!();
			transaction.error(error.to_string(), turbonone!());
			transaction
		})
}
