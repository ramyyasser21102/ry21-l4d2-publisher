use std::path::PathBuf;

use clap::{builder::PossibleValuesParser, value_parser, Arg, ArgGroup, ArgMatches, Command};

use crate::{
	decode_text,
	game::{has_other_arguments, GAMES},
	steam::{
		publishing::{upload, PublishError, UploadEvent},
		upload_request::UploadRequest,
	},
	addon_file::ExtractDestination,
	AddonFile,
};

lazy_static! {
	pub static ref CLI_MODE: bool = has_other_arguments();
}

fn path_argument(name: &'static str) -> Arg {
	Arg::new(name).long(name).value_name("PATH").value_parser(value_parser!(PathBuf))
}

fn item_arguments(command: Command) -> Command {
	command
		.args([
			path_argument("path").help("Addon folder, or a finished .vpk, .gma or .zip file"),
			Arg::new("title").long("title").value_name("TEXT"),
			Arg::new("description").long("description").value_name("TEXT"),
			path_argument("description-file").help("Text file that holds the description"),
			Arg::new("tags")
				.long("tags")
				.value_name("TAGS")
				.value_delimiter(',')
				.help("Workshop tags separated by commas, such as \"Scripts,Weapons\" for Left 4 Dead 2, \"tool,fun\" for Garry's Mod or \"Model,Character\" for Source Filmmaker"),
			path_argument("preview").help("Preview image: JPG, PNG or GIF, up to 1 MB"),
			Arg::new("visibility")
				.long("visibility")
				.value_parser(PossibleValuesParser::new(["public", "friends-only", "private", "unlisted"])),
		])
		.group(ArgGroup::new("description-source").args(["description", "description-file"]))
}

fn command() -> Command {
	let publish = item_arguments(Command::new("publish").about("Publish a new Workshop item and print its ID. Private unless --visibility says otherwise"))
		.mut_arg("path", |argument| argument.required(true))
		.mut_arg("title", |argument| argument.required(true))
		.mut_arg("tags", |argument| argument.required(true))
		.mut_group("description-source", |group| group.required(true));

	let update = item_arguments(Command::new("update").about("Update a Workshop item. Only what you pass is changed")).args([
		Arg::new("id").long("id").value_name("ID").required(true).value_parser(value_parser!(u64)),
		Arg::new("changes").long("changes").value_name("TEXT").help("Change note"),
	]);

	Command::new("workshop-publisher")
		.version(env!("CARGO_PKG_VERSION"))
		.about("Publish, extract and work with Steam Workshop addons")
		.args_conflicts_with_subcommands(true)
		.subcommands([publish, update])
		.arg(
			Arg::new("game")
				.long("game")
				.global(true)
				.value_parser(PossibleValuesParser::new(GAMES.map(|game| game.id)))
				.default_value(GAMES[0].id)
				.help("Game the addon is for"),
		)
		.args([
			path_argument("extract").short('e').value_name("FILE").help("Extracts a .vpk, .gma or uncompressed .zip file"),
			path_argument("out")
				.short('o')
				.help("Folder to extract to. Defaults to the game's Extracted folder")
				.requires("extract"),
		])
}

fn upload_request(arguments: &ArgMatches) -> Result<UploadRequest, PublishError> {
	let text = |name: &str| arguments.get_one::<String>(name).cloned();
	let path = |name: &str| arguments.get_one::<PathBuf>(name).cloned();

	let description = match path("description-file") {
		Some(file) => Some(decode_text(&std::fs::read(file)?)),
		None => text("description"),
	};
	Ok(UploadRequest {
		id: arguments.try_get_one("id").ok().flatten().copied(),
		path: path("path"),
		preview: path("preview"),
		title: text("title"),
		description,
		visibility: text("visibility").and_then(|visibility| serde_json::from_value(visibility.into()).ok()),
		tags: arguments
			.get_many::<String>("tags")
			.map(|tags| tags.map(|tag| tag.trim().to_owned()).collect()),
		changes: arguments.try_get_one("changes").ok().flatten().cloned(),
		images: None,
		ignore: app_data!().settings.read().ignore_globs.clone(),
		upscale: false,
	})
}

pub fn english(error: &str) -> String {
	let texts: serde_json::Value = serde_json::from_str(include_str!("../../i18n/en.json")).unwrap();
	let (key, data) = error.split_once(':').unwrap_or((error, ""));
	match texts[key].as_str() {
		Some(text) => text
			.replace("{game}", crate::game().name)
			.replace("{format}", &crate::game().format.extension().to_uppercase())
			.replace("{data}", data),
		None => error.to_owned(),
	}
}

fn run_upload(arguments: &ArgMatches) -> Result<(), String> {
	let on_event = |event| {
		match event {
			UploadEvent::Status(status) => std::eprintln!("{}", english(&status).split(" {").next().unwrap_or_default()),
			UploadEvent::Progress(progress) => std::eprint!("\r{:.0}%{}", progress * 100., if progress < 1. { "" } else { "\n" }),
			_ => {}
		}
		true
	};
	let published = upload_request(arguments)
		.and_then(|request| upload(&request, &on_event))
		.map_err(|error| error.to_string())?;

	std::println!("{}", published.id);
	std::eprintln!("https://steamcommunity.com/sharedfiles/filedetails/?id={}", published.id);
	if published.needs_legal_agreement {
		std::eprintln!("Accept the Workshop agreement to make the item visible: https://steamcommunity.com/workshop/workshoplegalagreement");
	}
	Ok(())
}

fn run_extract(path: &PathBuf, out: Option<&PathBuf>) -> Result<(), String> {
	let destination = out.cloned().map_or(ExtractDestination::Extracted, ExtractDestination::Directory);
	let extracted = AddonFile::open(path)
		.and_then(|mut vpk| vpk.extract(destination, &transaction!(), out.is_none()))
		.map_err(|error| error.to_string())?;
	std::println!("{}", extracted.display());
	Ok(())
}

#[cfg(target_os = "windows")]
fn attach_to_parent_console() {
	#[link(name = "kernel32")]
	extern "system" {
		fn AttachConsole(process_id: u32) -> i32;
	}
	const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
	unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

pub(super) fn run() -> Option<i32> {
	if !*CLI_MODE {
		return None;
	}

	#[cfg(target_os = "windows")]
	attach_to_parent_console();

	let matches = command().get_matches();
	let result = match (matches.subcommand(), matches.get_one::<PathBuf>("extract")) {
		(Some((_, arguments)), _) => run_upload(arguments),
		(None, Some(path)) => run_extract(path, matches.get_one("out")),
		(None, None) => Err("Nothing to do. See --help".to_owned()),
	};
	Some(match result {
		Ok(()) => 0,
		Err(error) => {
			std::eprintln!("Error: {}", english(&error));
			1
		}
	})
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::steam::remote_storage::Visibility;

	fn request(arguments: &str) -> UploadRequest {
		let matches = command().try_get_matches_from(format!("app|{arguments}").split('|')).unwrap();
		upload_request(matches.subcommand().unwrap().1).unwrap()
	}

	fn is_rejected(arguments: &str) -> bool {
		command().try_get_matches_from(format!("app|{arguments}").split('|')).is_err()
	}

	#[test]
	fn publish_reads_every_argument() {
		let request = request("publish|--path|addon|--title|My Mod|--description|Text|--tags|Scripts, Weapons|--preview|icon.jpg|--visibility|friends-only");
		assert_eq!(request.id, None);
		assert_eq!(request.path, Some("addon".into()));
		assert_eq!(request.title.as_deref(), Some("My Mod"));
		assert_eq!(request.description.as_deref(), Some("Text"));
		assert_eq!(request.tags, Some(vec!["Scripts".to_owned(), "Weapons".to_owned()]));
		assert_eq!(request.preview, Some("icon.jpg".into()));
		assert_eq!(request.visibility, Some(Visibility::FriendsOnly));
	}

	#[test]
	fn update_contains_only_what_was_passed() {
		let request = request("update|--id|123|--path|addon.vpk|--changes|Fixes");
		assert_eq!(request.id, Some(123));
		assert_eq!(request.path, Some("addon.vpk".into()));
		assert_eq!(request.changes.as_deref(), Some("Fixes"));
		assert!(request.title.is_none() && request.description.is_none() && request.tags.is_none());
		assert!(request.visibility.is_none() && request.preview.is_none());
	}

	#[test]
	fn description_can_come_from_a_file() {
		let file = std::env::temp_dir().join(format!("l4d2publisher_description_{}.txt", std::process::id()));
		std::fs::write(&file, "\u{feff}Line one\nLine two").unwrap();
		let request = request(&format!("update|--id|1|--description-file|{}", file.display()));
		std::fs::remove_file(&file).unwrap();
		assert_eq!(request.description.as_deref(), Some("Line one\nLine two"));
	}

	#[test]
	fn rejects_bad_arguments() {
		assert!(is_rejected("publish|--path|addon|--title|No tags|--description|Text"));
		assert!(is_rejected("publish|--path|addon|--title|No description|--tags|Scripts"));
		assert!(is_rejected("update|--path|addon"));
		assert!(is_rejected("update|--id|abc|--path|addon"));
		assert!(is_rejected("update|--id|1|--visibility|secret"));
		assert!(is_rejected("update|--id|1|--description|a|--description-file|b"));
		assert!(is_rejected("--out|folder"));
		assert!(is_rejected("update|--id|1|--path|addon|--game|tf2"));
		assert!(is_rejected("update|--id|1|--path|addon|--game|garrysmod|--game|left4dead2"));
		assert!(!is_rejected("update|--id|1|--path|addon|--game|garrysmod"));
		assert!(!is_rejected("update|--id|1|--path|addon|--game|sourcefilmmaker"));
	}

	#[test]
	fn errors_are_explained_in_english() {
		assert_eq!(english("ERR_ICON_INVALID_FORMAT"), "Icon must be a JPG, PNG or GIF");
		assert_eq!(english("ERR_STEAM_ERROR:a: b"), "Steam Error: a: b");
		assert_eq!(english("ERR_UNKNOWN_TAG:Nope"), "Not a Left 4 Dead 2 Workshop tag: Nope");
		assert_eq!(english("ERR_INVALID_CONTENT_PATH"), "Choose an addon folder or a VPK file");
		assert_eq!(english("ERR_VPK_FORMAT_ERROR"), "Corrupted addon file");
		assert_eq!(english("ERR_NOT_TRANSLATED"), "ERR_NOT_TRANSLATED");
	}
}
