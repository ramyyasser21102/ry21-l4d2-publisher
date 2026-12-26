use std::{
	cell::RefCell,
	fs::{self, File},
	io::{BufRead, BufReader, Write},
	path::{Path, PathBuf},
	process::{Command, Stdio},
	time::{SystemTime, UNIX_EPOCH},
};

use image::{DynamicImage, GenericImageView, ImageError, ImageFormat};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use steamworks::PublishedFileId;

use super::{
	remote_storage::{ItemChanges, NewItem, Published, SteamSession, UploadError, UploadStep, Visibility},
	ugc::ItemDetails,
	upload_request::UploadRequest,
};
use crate::{
	addon_file::{
		files_to_pack, gma,
		vpk::{self, ADDON_INFO},
		zip,
		AddonEntry, AddonError, AddonFile, Format,
	},
	game,
	game::{game_arguments, UploadSystem},
	Transaction,
};

pub const UPLOAD_PROCESS_ARGUMENT: &str = "upload-process";

type Report<'a> = &'a dyn Fn(UploadEvent) -> bool;

#[derive(Debug)]
pub enum PublishError {
	MissingField(&'static str),
	FieldTooLong(&'static str),
	UnknownTag(String),
	TooManyTags(String),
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
	AddonFile(AddonError),
	Upload(UploadError),
}
impl std::fmt::Display for PublishError {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		match self {
			PublishError::MissingField(field) => write!(f, "ERR_MISSING_FIELD:{field}"),
			PublishError::FieldTooLong(field) => write!(f, "ERR_FIELD_TOO_LONG:{field}"),
			PublishError::UnknownTag(tag) => write!(f, "ERR_UNKNOWN_TAG:{tag}"),
			PublishError::TooManyTags(tags) => write!(f, "ERR_TOO_MANY_TAGS:{tags}"),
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
			PublishError::AddonFile(error) => error.fmt(f),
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
impl From<AddonError> for PublishError {
	fn from(error: AddonError) -> PublishError {
		PublishError::AddonFile(error)
	}
}
impl From<UploadError> for PublishError {
	fn from(error: UploadError) -> PublishError {
		PublishError::Upload(error)
	}
}

const WORKSHOP_ICON_MAX_SIZE: u64 = 1048576;
const WORKSHOP_ICON_MIN_SIZE: u64 = 16;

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

fn addon_files(path: &Path, ignore: &[String]) -> Result<Vec<AddonEntry>, PublishError> {
	let format = game().format;
	let mut files = if path.is_dir() {
		let sources = match format {
			Format::Vpk | Format::Zip => files_to_pack(path, ignore)?,
			Format::Gma => gma::files_to_pack(path, ignore)?,
		};
		sources
			.into_iter()
			.map(|(entry_path, source)| {
				Ok(AddonEntry {
					path: entry_path,
					size: source.metadata()?.len(),
					crc: 0,
					offset: 0,
					preload: Vec::new(),
				})
			})
			.collect::<std::io::Result<Vec<_>>>()?
	} else if path.is_file() && crate::path::has_extension(path, format.extension()) {
		AddonFile::open(path)?.entries()?.values().cloned().collect()
	} else {
		return Err(PublishError::InvalidContentPath);
	};

	if files.is_empty() {
		return Err(PublishError::NoEntries);
	}
	match format {
		Format::Vpk if !files.iter().any(|file| file.path.eq_ignore_ascii_case(ADDON_INFO)) => return Err(PublishError::MissingAddonInfo),
		Format::Vpk => {}
		Format::Zip => {
			zip::content_folder(files.iter().map(|file| file.path.as_str()))?;
		}
		Format::Gma => gma::check_allowed(files.iter().map(|file| file.path.to_lowercase()))?,
	}
	files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
	Ok(files)
}

fn cloud_name(files: &[AddonEntry]) -> Result<Option<String>, PublishError> {
	Ok(match game().format {
		Format::Zip => Some(zip::cloud_name(zip::content_folder(files.iter().map(|file| file.path.as_str()))?)),
		Format::Vpk | Format::Gma => None,
	})
}

fn package_file(path: &Path, ignore: &[String], workspace: &Workspace, report: Report) -> Result<PathBuf, PublishError> {
	if path.is_file() {
		return Ok(path.to_owned());
	}

	let name = fs::canonicalize(path)?.file_name().unwrap_or("addon".as_ref()).to_string_lossy().into_owned();
	let format = game().format;
	let package = workspace.0.join(format!("{name}.{}", format.extension()));
	let pack = if matches!(format, Format::Zip) { zip::pack } else { vpk::pack };
	pack(path, &package, ignore, &|progress| report(UploadEvent::Progress(progress)))?;
	Ok(package)
}

fn gma_folder(
	path: &Path,
	request: &UploadRequest,
	published: Option<&ItemDetails>,
	workspace: &Workspace,
	report: Report,
) -> Result<PathBuf, PublishError> {
	let folder = workspace.0.join("content");
	fs::create_dir_all(&folder)?;
	let package = folder.join("addon.gma");
	if path.is_file() {
		fs::hard_link(path, &package).or_else(|_| fs::copy(path, &package).map(|_| ()))?;
		return Ok(folder);
	}

	let title = request.title.as_ref().or(published.map(|item| &item.title));
	let tags = request.tags.as_ref().or(published.map(|item| &item.tags));
	let in_group = |group| tags.map(|tags| game().tags_in_group(group, tags)).unwrap_or_default();
	let description = gma::Description {
		title: title.ok_or(PublishError::MissingField("title"))?,
		addon_type: in_group("type").first().ok_or(PublishError::MissingField("tags"))?,
		tags: &in_group("tags"),
	};
	gma::pack(path, &package, &description, &request.ignore, &|progress| report(UploadEvent::Progress(progress)))?;
	Ok(folder)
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
			fs::write(&path, game().default_icon)?;
			Ok(Some(path))
		}
		None => Ok(None),
	}
}

fn report_status(name: &str, report: Report) -> Result<(), PublishError> {
	report(UploadEvent::Status(name.to_owned())).then_some(()).ok_or(PublishError::Cancelled)
}

fn report_step(step: UploadStep, report: Report) -> bool {
	match step {
		UploadStep::Uploading(progress) => report(UploadEvent::Progress(progress)),
		UploadStep::Committing => report(UploadEvent::Status("PUBLISH_COMMITTING_CHANGES".to_owned())),
	}
}

fn upload_to_remote_storage(
	request: &UploadRequest,
	authoring_tools_app_id: u32,
	content_name: Option<&str>,
	preview: Option<&Path>,
	workspace: &Workspace,
	report: Report,
) -> Result<(SteamSession, Published), PublishError> {
	if request.path.is_some() {
		report_status("PUBLISH_PACKING", report)?;
	}
	let package = request
		.path
		.as_deref()
		.map(|path| package_file(path, &request.ignore, workspace, report))
		.transpose()?;

	report_status("PUBLISH_STARTING", report)?;
	let session = match request.id {
		Some(id) => SteamSession::connect_as_creator(id, authoring_tools_app_id)?,
		None => SteamSession::connect(authoring_tools_app_id)?,
	};
	session.delete_stale_files();

	if request.changes_item() {
		report_status("PUBLISH_UPLOADING_CONTENT", report)?;
	}
	let on_step = |step| report_step(step, report);
	let tags = request.tags.as_ref().map(|tags| game().upload_tags(tags));
	let published = match request.id {
		Some(id) if !request.changes_item() => Ok(Published::unchanged(id)),
		Some(id) => session.update(
			id,
			&ItemChanges {
				content: package.as_deref(),
				content_name,
				preview,
				title: request.title.as_deref(),
				description: request.description.as_deref(),
				visibility: request.visibility,
				tags: tags.as_deref(),
				change_note: request.changes.as_deref(),
			},
			&on_step,
		),
		None => session.publish(
			&NewItem {
				content: package.as_deref().ok_or(PublishError::MissingField("path"))?,
				content_name,
				preview: preview.ok_or(PublishError::MissingField("preview"))?,
				title: request.title.as_deref().unwrap_or_default(),
				description: request.description.as_deref().unwrap_or_default(),
				visibility: request.visibility.unwrap_or(Visibility::Private),
				tags: tags.as_deref().unwrap_or_default(),
			},
			&on_step,
		),
	}?;
	Ok((session, published))
}

fn upload_to_ugc(
	request: &UploadRequest,
	preview: Option<&Path>,
	workspace: &Workspace,
	report: Report,
) -> Result<(SteamSession, Published), PublishError> {
	report_status("PUBLISH_STARTING", report)?;
	let session = SteamSession::connect(game().app_id.0)?;
	let details = request.id.map(|id| session.item_details(id)).transpose()?;
	if let (Some(id), false) = (request.id, request.changes_item()) {
		return Ok((session, Published::unchanged(id)));
	}

	if request.path.is_some() {
		report_status("PUBLISH_PACKING", report)?;
	}
	let content = request
		.path
		.as_deref()
		.map(|path| gma_folder(path, request, details.as_ref(), workspace, report))
		.transpose()?;
	let tags = request.tags.as_ref().map(|tags| game().upload_tags(tags));

	report_status("PUBLISH_UPLOADING_CONTENT", report)?;
	let is_new = request.id.is_none();
	let changes = ItemChanges {
		content: content.as_deref(),
		content_name: None,
		preview,
		title: request.title.as_deref(),
		description: request.description.as_deref(),
		visibility: request.visibility.or(is_new.then_some(Visibility::Private)),
		tags: tags.as_deref(),
		change_note: request.changes.as_deref(),
	};
	let id = request.id.map_or_else(|| session.create_item(), Ok)?;
	match session.update_item(id, &changes, &|step| report_step(step, report)) {
		Ok(published) => Ok((session, published)),
		Err(error) => {
			if is_new {
				session.delete_item(id).ok();
			}
			Err(error.into())
		}
	}
}

pub fn upload(request: &UploadRequest, report: Report) -> Result<Published, PublishError> {
	request.validate()?;
	if let Some(images) = &request.images {
		images.validate()?;
	}
	let content_name = match &request.path {
		Some(path) => cloud_name(&addon_files(path, &request.ignore)?)?,
		None => None,
	};
	let workspace = Workspace::create()?;

	if request.preview.is_some() {
		report_status("PUBLISH_PROCESSING_ICON", report)?;
	}
	let preview = preview(request, &workspace)?;

	let (session, mut published) = match game().upload_system {
		UploadSystem::RemoteStorage { authoring_tools_app_id } => {
			upload_to_remote_storage(request, authoring_tools_app_id, content_name.as_deref(), preview.as_deref(), &workspace, report)?
		}
		UploadSystem::Ugc => upload_to_ugc(request, preview.as_deref(), &workspace, report)?,
	};

	if let Some(images) = &request.images {
		let change_note = request.changes.as_deref().filter(|_| !request.changes_item());
		let sent = report_status("PUBLISH_UPLOADING_IMAGES", report)
			.and_then(|_| session.change_showcase(published.id, images, change_note, &workspace.0));
		match sent {
			Err(error) if request.changes_item() => published.images_error = Some(error.to_string()),
			sent => sent?,
		}
	}

	if request.id.is_none() && report_status("PUBLISH_FINISHING", report).is_err() {
		match game().upload_system {
			UploadSystem::RemoteStorage { .. } => session.delete(published.id)?,
			UploadSystem::Ugc => session.delete_item(published.id)?,
		}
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
	command.args(arguments).args(game_arguments(game()));
	#[cfg(target_os = "windows")]
	{
		use std::os::windows::process::CommandExt;
		const CREATE_NO_WINDOW: u32 = 0x08000000;
		command.creation_flags(CREATE_NO_WINDOW);
	}
	Ok(command)
}

fn one_at_a_time<T>(upload: impl FnOnce() -> T) -> T {
	static UPLOADING: Mutex<()> = parking_lot::const_mutex(());
	let _uploading = UPLOADING.lock();
	upload()
}

fn upload_in_own_process(request: &UploadRequest, transaction: &Transaction) -> Result<Published, String> {
	if transaction.aborted() {
		return Err(PublishError::Cancelled.to_string());
	}
	println!("Uploading {}", request.id.map_or("a new addon".to_owned(), |id| format!("addon {id}")));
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
pub fn check_addon(path: PathBuf) -> Result<(Vec<AddonEntry>, u64), PublishError> {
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

	rayon::spawn(move || match one_at_a_time(|| upload_in_own_process(&request, &transaction)) {
		Ok(published) => {
			println!("Published addon {}", published.id);
			if let Some(error) = &published.images_error {
				log!(Warn, "The showcase was not published: {error}");
			}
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

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn uploads_wait_for_each_other() {
		let running = std::sync::atomic::AtomicUsize::new(0);
		std::thread::scope(|threads| {
			let uploads: Vec<_> = (0..4)
				.map(|_| {
					threads.spawn(|| {
						one_at_a_time(|| {
							let others = running.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
							sleep_ms!(20);
							running.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
							others
						})
					})
				})
				.collect();
			for upload in uploads {
				assert_eq!(upload.join().unwrap(), 0);
			}
		});
	}
}
