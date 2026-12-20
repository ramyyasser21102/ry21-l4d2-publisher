use std::{
	path::{Path, PathBuf},
	sync::OnceLock,
};

use serde::Serialize;
use steamworks::AppId;

use crate::{addon_file::Format, steam::publishing::PublishError};

const GAME_ARGUMENT: &str = "--game";

#[derive(Debug, Clone, Copy)]
pub enum UploadSystem {
	RemoteStorage { authoring_tools_app_id: u32 },
	Ugc,
}

#[derive(Debug, Serialize)]
pub struct TagGroup {
	name: &'static str,
	tags: &'static [&'static str],
	required: bool,
	limit: Option<usize>,
}
impl TagGroup {
	const fn unlimited(name: &'static str, tags: &'static [&'static str]) -> Self {
		Self {
			name,
			tags,
			required: false,
			limit: None,
		}
	}
}

#[derive(Debug, Serialize)]
pub struct Game {
	pub id: &'static str,
	pub name: &'static str,
	pub format: Format,
	pub app_id: AppId,
	#[serde(skip)]
	pub upload_system: UploadSystem,
	pub addons_folder: &'static str,
	pub tags: &'static [TagGroup],
	#[serde(skip)]
	pub default_icon: &'static [u8],
}
impl Game {
	pub fn addons_dir(&self, game_dir: &Path) -> PathBuf {
		game_dir.join(self.addons_folder).components().collect()
	}

	pub fn workshop_dir(&self, game_dir: &Path) -> Option<PathBuf> {
		let steam_apps = game_dir.ancestors().nth(2)?;
		Some(steam_apps.join("workshop/content").join(self.app_id.0.to_string()).components().collect())
	}

	pub fn check_tags(&self, tags: &[String]) -> Result<(), PublishError> {
		let is_known = |tag: &str| self.tags.iter().any(|group| group.tags.contains(&tag));
		if tags.is_empty() {
			return Err(PublishError::MissingField("tags"));
		}
		if let Some(tag) = tags.iter().find(|tag| !is_known(tag)) {
			return Err(PublishError::UnknownTag(tag.to_owned()));
		}
		for group in self.tags {
			let chosen: Vec<&str> = tags.iter().map(String::as_str).filter(|tag| group.tags.contains(tag)).collect();
			if group.required && chosen.is_empty() {
				return Err(PublishError::MissingField("tags"));
			}
			if group.limit.is_some_and(|limit| chosen.len() > limit) {
				return Err(PublishError::TooManyTags(chosen.join(", ")));
			}
		}
		Ok(())
	}

	pub fn tags_in_group(&self, group: &str, tags: &[String]) -> Vec<&'static str> {
		self.tags
			.iter()
			.filter(|known| known.name == group)
			.flat_map(|group| group.tags)
			.filter(|known| tags.iter().any(|tag| tag.eq_ignore_ascii_case(known)))
			.copied()
			.collect()
	}
}

pub static LEFT_4_DEAD_2: Game = Game {
	id: "left4dead2",
	name: "Left 4 Dead 2",
	format: Format::Vpk,
	app_id: AppId(550),
	upload_system: UploadSystem::RemoteStorage { authoring_tools_app_id: 563 },
	addons_folder: "left4dead2/addons",
	tags: &[
		TagGroup::unlimited(
			"survivors",
			&["Survivors", "Bill", "Francis", "Louis", "Zoey", "Coach", "Ellis", "Nick", "Rochelle"],
		),
		TagGroup::unlimited(
			"infected",
			&[
				"Common Infected",
				"Special Infected",
				"Boomer",
				"Charger",
				"Hunter",
				"Jockey",
				"Smoker",
				"Spitter",
				"Tank",
				"Witch",
			],
		),
		TagGroup::unlimited(
			"content",
			&[
				"Campaigns",
				"Weapons",
				"Items",
				"Sounds",
				"Scripts",
				"UI",
				"Miscellaneous",
				"Models",
				"Textures",
			],
		),
		TagGroup::unlimited(
			"modes",
			&[
				"Single Player",
				"Co-op",
				"Versus",
				"Scavenge",
				"Survival",
				"Realism",
				"Realism Versus",
				"Mutations",
			],
		),
		TagGroup::unlimited(
			"weapons",
			&[
				"Grenade Launcher",
				"M60",
				"Melee",
				"Pistol",
				"Rifle",
				"Shotgun",
				"SMG",
				"Sniper",
				"Throwable",
			],
		),
		TagGroup::unlimited("items", &["Adrenaline", "Defibrillator", "Medkit", "Pills", "Other"]),
	],
	default_icon: include_bytes!("../../public/img/left4dead2/default_icon.png"),
};

pub static GARRYS_MOD: Game = Game {
	id: "garrysmod",
	name: "Garry's Mod",
	format: Format::Gma,
	app_id: AppId(4000),
	upload_system: UploadSystem::Ugc,
	addons_folder: "garrysmod/addons",
	tags: &[
		TagGroup {
			name: "type",
			tags: &[
				"ServerContent",
				"gamemode",
				"map",
				"weapon",
				"vehicle",
				"npc",
				"tool",
				"effects",
				"model",
				"entity",
			],
			required: true,
			limit: Some(1),
		},
		TagGroup {
			name: "tags",
			tags: &["fun", "roleplay", "scenic", "movie", "realism", "cartoon", "water", "comic", "build"],
			required: false,
			limit: Some(2),
		},
	],
	default_icon: include_bytes!("../../public/img/garrysmod/default_icon.png"),
};

pub static GAMES: [&Game; 2] = [&LEFT_4_DEAD_2, &GARRYS_MOD];

lazy_static! {
	static ref ARGUMENTS: (Option<&'static Game>, Vec<String>) =
		take_game(std::env::args_os().skip(1).map(|argument| argument.to_string_lossy().into_owned()).collect());
}

static LAST_GAME: OnceLock<String> = OnceLock::new();

pub fn game() -> &'static Game {
	first_choice(ARGUMENTS.0, LAST_GAME.get().map(String::as_str))
}

pub fn open_with(last_game: String) {
	LAST_GAME.set(last_game).ok();
}

pub fn find_game(id: &str) -> Option<&'static Game> {
	GAMES.into_iter().find(|game| game.id == id)
}

fn first_choice(asked_for: Option<&'static Game>, last_game: Option<&str>) -> &'static Game {
	asked_for.or_else(|| find_game(last_game?)).unwrap_or(GAMES[0])
}

pub fn has_other_arguments() -> bool {
	!ARGUMENTS.1.is_empty()
}

pub fn game_arguments(game: &Game) -> [&'static str; 2] {
	[GAME_ARGUMENT, game.id]
}

fn take_game(mut arguments: Vec<String>) -> (Option<&'static Game>, Vec<String>) {
	let chosen = arguments.iter().enumerate().find_map(|(position, argument)| {
		let (id, length) = match argument.strip_prefix(GAME_ARGUMENT)? {
			"" => (arguments.get(position + 1)?.as_str(), 2),
			value => (value.strip_prefix('=')?, 1),
		};
		Some((find_game(id)?, position..position + length))
	});
	let Some((game, range)) = chosen else {
		return (None, arguments);
	};
	arguments.drain(range);
	(Some(game), arguments)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn texts(texts: &[&str]) -> Vec<String> {
		texts.iter().map(|text| text.to_string()).collect()
	}

	fn error(game: &Game, tags: &[&str]) -> String {
		game.check_tags(&texts(tags)).unwrap_err().to_string()
	}

	#[test]
	fn addons_folder_uses_the_separator_of_the_system() {
		let folder = LEFT_4_DEAD_2.addons_dir(Path::new("game"));
		let expected: PathBuf = ["game", "left4dead2", "addons"].iter().collect();
		assert_eq!(folder.as_os_str(), expected.as_os_str());
	}

	#[test]
	fn left_4_dead_2_takes_any_of_its_tags() {
		let every_tag: Vec<&str> = LEFT_4_DEAD_2.tags.iter().flat_map(|group| group.tags).copied().collect();
		assert_eq!(every_tag.len(), 50);
		assert!(LEFT_4_DEAD_2.check_tags(&texts(&every_tag)).is_ok());
		assert_eq!(error(&LEFT_4_DEAD_2, &["witch"]), "ERR_UNKNOWN_TAG:witch");
		assert_eq!(error(&LEFT_4_DEAD_2, &[]), "ERR_MISSING_FIELD:tags");
	}

	#[test]
	fn garrys_mod_takes_one_type_and_up_to_two_tags() {
		assert!(GARRYS_MOD.check_tags(&texts(&["tool"])).is_ok());
		assert!(GARRYS_MOD.check_tags(&texts(&["fun", "ServerContent", "build"])).is_ok());
		assert_eq!(error(&GARRYS_MOD, &["fun"]), "ERR_MISSING_FIELD:tags");
		assert_eq!(error(&GARRYS_MOD, &["tool", "map"]), "ERR_TOO_MANY_TAGS:tool, map");
		assert_eq!(error(&GARRYS_MOD, &["tool", "fun", "build", "water"]), "ERR_TOO_MANY_TAGS:fun, build, water");
		assert_eq!(error(&GARRYS_MOD, &["tool", "Witch"]), "ERR_UNKNOWN_TAG:Witch");
	}

	#[test]
	fn tags_from_steam_are_sorted_into_their_groups() {
		let tags = texts(&["Addon", "Build", "Tool", "fun"]);
		assert_eq!(GARRYS_MOD.tags_in_group("type", &tags), ["tool"]);
		assert_eq!(GARRYS_MOD.tags_in_group("tags", &tags), ["fun", "build"]);
	}

	#[test]
	fn the_game_is_taken_out_of_the_arguments() {
		for arguments in [&["publish", "--game", "garrysmod", "--path", "addon"][..], &["publish", "--game=garrysmod", "--path", "addon"]] {
			let (game, others) = take_game(texts(arguments));
			assert_eq!((game.unwrap().id, others), ("garrysmod", texts(&["publish", "--path", "addon"])));
		}
		assert!(take_game(texts(&["--game", "garrysmod"])).1.is_empty());
		assert!(take_game(vec![]).0.is_none());
	}

	#[test]
	fn an_unknown_game_stays_in_the_arguments() {
		for arguments in [&["--game", "tf2"][..], &["--game=tf2"], &["--game"], &["--games", "garrysmod"]] {
			let (game, others) = take_game(texts(arguments));
			assert!(game.is_none());
			assert_eq!(others, texts(arguments));
		}
	}

	#[test]
	fn the_window_opens_with_the_last_game_unless_another_one_is_asked_for() {
		assert_eq!(first_choice(None, Some("garrysmod")).id, "garrysmod");
		assert_eq!(first_choice(Some(&LEFT_4_DEAD_2), Some("garrysmod")).id, "left4dead2");
		assert_eq!(first_choice(None, Some("tf2")).id, "left4dead2");
		assert_eq!(first_choice(None, None).id, "left4dead2");
	}

	#[test]
	fn the_window_knows_the_steam_number_of_the_game() {
		assert_eq!(json!(&LEFT_4_DEAD_2)["app_id"], 550);
		assert_eq!(json!(&GARRYS_MOD)["app_id"], 4000);
	}

	#[test]
	fn every_game_has_its_own_small_default_icon() {
		assert_ne!(LEFT_4_DEAD_2.default_icon, GARRYS_MOD.default_icon);
		for game in GAMES {
			assert!(game.default_icon.len() < 1_000_000, "{}", game.id);
		}
	}
}
