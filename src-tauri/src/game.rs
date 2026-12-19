use std::path::{Path, PathBuf};

use serde::Serialize;
use steamworks::AppId;

#[derive(Debug, Serialize)]
pub struct Game {
	pub name: &'static str,
	#[serde(skip)]
	pub app_id: AppId,
	#[serde(skip)]
	pub authoring_tools_app_id: u32,
	pub addons_folder: &'static str,
	pub tags: &'static [(&'static str, &'static [&'static str])],
	#[serde(skip)]
	pub default_icon: &'static [u8],
}
impl Game {
	pub fn addons_dir(&self, game_dir: &Path) -> PathBuf {
		game_dir.join(self.addons_folder).components().collect()
	}

	pub fn has_tag(&self, tag: &str) -> bool {
		self.tags.iter().any(|(_, tags)| tags.contains(&tag))
	}
}

static LEFT_4_DEAD_2: Game = Game {
	name: "Left 4 Dead 2",
	app_id: AppId(550),
	authoring_tools_app_id: 563,
	addons_folder: "left4dead2/addons",
	tags: &[
		(
			"survivors",
			&["Survivors", "Bill", "Francis", "Louis", "Zoey", "Coach", "Ellis", "Nick", "Rochelle"],
		),
		(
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
		(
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
		(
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
		(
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
		("items", &["Adrenaline", "Defibrillator", "Medkit", "Pills", "Other"]),
	],
	default_icon: include_bytes!("../../public/img/default_icon.png"),
};

pub fn game() -> &'static Game {
	&LEFT_4_DEAD_2
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn addons_folder_uses_the_separator_of_the_system() {
		let folder = LEFT_4_DEAD_2.addons_dir(Path::new("game"));
		let expected: PathBuf = ["game", "left4dead2", "addons"].iter().collect();
		assert_eq!(folder.as_os_str(), expected.as_os_str());
	}

	#[test]
	fn knows_every_workshop_tag() {
		assert_eq!(LEFT_4_DEAD_2.tags.iter().map(|(_, tags)| tags.len()).sum::<usize>(), 50);
		assert!(LEFT_4_DEAD_2.has_tag("Witch"));
		assert!(!LEFT_4_DEAD_2.has_tag("witch"));
	}
}
