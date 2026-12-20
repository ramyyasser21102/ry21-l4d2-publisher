use std::{
	collections::BTreeMap,
	fs,
	path::{Path, PathBuf},
	sync::atomic::{AtomicU32, Ordering},
};

use super::{
	clear_existing,
	vpk::{addon_info, pack},
	ExtractionOverwriteMode, AddonError, AddonFile,
};

pub(crate) struct TestFolder(PathBuf);
impl TestFolder {
	pub fn new() -> Self {
		static NEXT: AtomicU32 = AtomicU32::new(0);
		let name = format!("l4d2publisher_test_{}_{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
		let path = std::env::temp_dir().join(name);
		fs::create_dir_all(&path).unwrap();
		Self(path)
	}

	pub fn with_files(files: &[(&str, &[u8])]) -> Self {
		let folder = Self::new();
		for (path, content) in files {
			let path = folder.join(path);
			fs::create_dir_all(path.parent().unwrap()).unwrap();
			fs::write(path, content).unwrap();
		}
		folder
	}

	fn vpk(content: &[u8]) -> (Self, PathBuf) {
		let folder = Self::with_files(&[("addon.vpk", content)]);
		let path = folder.join("addon.vpk");
		(folder, path)
	}
}
impl std::ops::Deref for TestFolder {
	type Target = Path;
	fn deref(&self) -> &Path {
		&self.0
	}
}
impl Drop for TestFolder {
	fn drop(&mut self) {
		fs::remove_dir_all(&self.0).ok();
	}
}

struct RawEntry<'a> {
	extension: &'a str,
	folder: &'a str,
	name: &'a str,
	preload: &'a [u8],
	archive: u16,
	offset: u32,
	length: u32,
}
impl Default for RawEntry<'_> {
	fn default() -> Self {
		Self {
			extension: "txt",
			folder: "scripts",
			name: "a",
			preload: b"",
			archive: 0x7fff,
			offset: 0,
			length: 0,
		}
	}
}

fn raw_vpk(version: u32, entries: &[RawEntry], data: &[u8]) -> Vec<u8> {
	let mut tree = Vec::new();
	for entry in entries {
		for text in [entry.extension, entry.folder, entry.name] {
			tree.extend(text.as_bytes());
			tree.push(0);
		}
		tree.extend(0u32.to_le_bytes());
		tree.extend((entry.preload.len() as u16).to_le_bytes());
		tree.extend(entry.archive.to_le_bytes());
		tree.extend(entry.offset.to_le_bytes());
		tree.extend(entry.length.to_le_bytes());
		tree.extend(0xffffu16.to_le_bytes());
		tree.extend(entry.preload);
		tree.extend([0, 0]);
	}
	tree.push(0);

	let mut vpk = Vec::new();
	vpk.extend(0x55aa1234u32.to_le_bytes());
	vpk.extend(version.to_le_bytes());
	vpk.extend((tree.len() as u32).to_le_bytes());
	if version == 2 {
		vpk.extend([0; 16]);
	}
	vpk.extend(tree);
	vpk.extend(data);
	vpk
}

pub(super) fn unpack(path: &Path) -> Result<BTreeMap<String, Vec<u8>>, AddonError> {
	let mut vpk = AddonFile::open(path)?;
	vpk.entries()?;
	let destination = TestFolder::new();
	vpk.unpack(&destination, &|_| true)?;
	Ok(vpk
		.entries
		.unwrap()
		.into_keys()
		.map(|entry| {
			let content = fs::read(destination.join(&entry)).unwrap();
			(entry, content)
		})
		.collect())
}

#[test]
fn packed_files_unpack_unchanged() {
	let large = vec![7u8; 3 * 1024 * 1024];
	let files: &[(&str, &[u8])] = &[
		("addoninfo.txt", b"info"),
		("scripts/vscripts/a.nut", b"first"),
		("scripts/b.txt", b"second"),
		("scripts/empty.txt", b""),
		("scripts/no_extension", b"third"),
		("maps/two.dots.bsp", b"map"),
		("materials/large.vtf", &large),
	];
	let source = TestFolder::with_files(files);
	let output = TestFolder::new();
	let package = output.join("addon.vpk");

	pack(&source, &package, &[], &|_| true).unwrap();

	let expected: BTreeMap<String, Vec<u8>> = files.iter().map(|(path, content)| (path.to_string(), content.to_vec())).collect();
	assert_eq!(unpack(&package).unwrap(), expected);
}

#[test]
fn packing_lowercases_paths_and_skips_ignored_files() {
	let source = TestFolder::with_files(&[
		("AddonInfo.txt", b"info"),
		("Scripts/A.txt", b"a"),
		("notes.psd", b"x"),
		(".git/index", b"x"),
		("scripts/secret.txt", b"x"),
	]);
	let output = TestFolder::new();
	let package = output.join("addon.vpk");

	pack(&source, &package, &["scripts/secret.txt".to_owned()], &|_| true).unwrap();

	let paths: Vec<String> = unpack(&package).unwrap().into_keys().collect();
	assert_eq!(paths, ["addoninfo.txt", "scripts/a.txt"]);
}

#[test]
fn packing_refuses_names_the_format_cannot_hold() {
	let source = TestFolder::with_files(&[("addoninfo.txt", b"info"), ("scripts/.hidden", b"x")]);
	let output = TestFolder::new();
	let result = pack(&source, &output.join("addon.vpk"), &[], &|_| true);
	assert!(matches!(result, Err(AddonError::UnsupportedName(path)) if path == "scripts/.hidden"));
}

#[test]
fn packing_stops_when_cancelled() {
	let source = TestFolder::with_files(&[("addoninfo.txt", b"info")]);
	let output = TestFolder::new();
	assert!(matches!(pack(&source, &output.join("addon.vpk"), &[], &|_| false), Err(AddonError::Cancelled)));
}

#[test]
fn reads_both_versions_and_preloaded_bytes() {
	for version in [1, 2] {
		let entries = [RawEntry {
			preload: b"pre",
			offset: 1,
			length: 4,
			..Default::default()
		}];
		let (_folder, path) = TestFolder::vpk(&raw_vpk(version, &entries, b"_data"));
		assert_eq!(unpack(&path).unwrap()["scripts/a.txt"], b"predata");
	}
}

#[test]
fn rejects_files_that_are_not_usable_vpks() {
	let valid = raw_vpk(1, &[RawEntry { length: 4, ..Default::default() }], b"data");
	let mut huge_tree = valid.clone();
	huge_tree[8..12].copy_from_slice(&u32::MAX.to_le_bytes());

	let (_a, not_a_vpk) = TestFolder::vpk(b"hello, this is text");
	let (_b, unknown_version) = TestFolder::vpk(&raw_vpk(3, &[], b""));
	let (_c, cut_off_tree) = TestFolder::vpk(&valid[..20]);
	let (_d, cut_off_data) = TestFolder::vpk(&valid[..valid.len() - 2]);
	let (_e, huge_tree) = TestFolder::vpk(&huge_tree);
	let (_f, empty) = TestFolder::vpk(b"");

	assert!(matches!(unpack(&not_a_vpk), Err(AddonError::InvalidHeader)));
	assert!(matches!(unpack(&empty), Err(AddonError::InvalidHeader)));
	assert!(matches!(unpack(&unknown_version), Err(AddonError::FormatError)));
	assert!(matches!(unpack(&cut_off_tree), Err(AddonError::FormatError)));
	assert!(matches!(unpack(&cut_off_data), Err(AddonError::FormatError)));
	assert!(matches!(unpack(&huge_tree), Err(AddonError::FormatError)));
}

#[test]
fn rejects_multi_part_packages() {
	let entries = [RawEntry { archive: 0, length: 4, ..Default::default() }];
	let (_folder, path) = TestFolder::vpk(&raw_vpk(1, &entries, b""));
	assert!(matches!(unpack(&path), Err(AddonError::MultiPart)));
}

#[test]
fn never_unpacks_outside_the_destination() {
	let entries = [
		RawEntry { folder: "../..", name: "evil", length: 4, ..Default::default() },
		RawEntry { folder: "c:", name: "evil", length: 4, ..Default::default() },
		RawEntry { name: "good", length: 4, ..Default::default() },
	];
	let (_folder, path) = TestFolder::vpk(&raw_vpk(1, &entries, b"data"));
	let paths: Vec<String> = unpack(&path).unwrap().into_keys().collect();
	assert_eq!(paths, ["scripts/good.txt"]);
}

#[test]
fn metadata_comes_from_addoninfo() {
	let source = TestFolder::with_files(&[(
		"addoninfo.txt",
		b"\"AddonInfo\"\n{\n\tAddonTitle \"My Mod\"\n\tAddonAuthor \"Me\"\n\tAddonContent_Map 0\n\tAddonContent_Script 1\n}",
	)]);
	let output = TestFolder::new();
	let package = output.join("addon.vpk");
	pack(&source, &package, &[], &|_| true).unwrap();

	let mut vpk = AddonFile::open(&package).unwrap();
	let metadata = vpk.metadata().unwrap();
	assert_eq!(metadata.title, "My Mod");
	assert_eq!(metadata.addon_type.as_deref(), Some("Script"));
	assert!(vpk.entries.is_none());
}

#[test]
fn metadata_falls_back_to_the_file_name() {
	let (_folder, path) = TestFolder::vpk(&raw_vpk(1, &[], b""));
	assert_eq!(AddonFile::open(&path).unwrap().metadata().unwrap().title, "addon");
}

#[test]
fn addon_info_reads_quoted_and_bare_styles() {
	let quoted = addon_info::parse("\"AddonInfo\"\n{\n\t\"addonTitle\" \"Quoted // title\"\n\t\"addonVersion\" \"2\"\n}");
	assert_eq!(quoted["addontitle"], "Quoted // title");
	assert_eq!(quoted["addonversion"], "2");

	let bare = addon_info::parse(
		"\"AddonInfo\"\r\n{\r\naddontitle\t\t\"Urik Game Menu\"\r\nparsedate 1\r\n// note \"x\" \"y\"\r\naddonTagline \"\"\r\naddonSteamAppID\t550\r\n}\r\n//credits\r\n//Urik_Kane - creator",
	);
	assert_eq!(bare["addontitle"], "Urik Game Menu");
	assert_eq!(bare["parsedate"], "1");
	assert_eq!(bare["addontagline"], "");
	assert_eq!(bare["addonsteamappid"], "550");
	assert_eq!(bare.len(), 4);
}

#[test]
fn addon_info_survives_broken_files() {
	assert!(addon_info::parse("").is_empty());
	assert!(addon_info::parse("just some text").is_empty());
	assert_eq!(addon_info::parse("AddonInfo { AddonTitle \"Never closed")["addontitle"], "Never closed");
	assert_eq!(addon_info::parse("AddonInfo { Nested { a b } AddonTitle Mod }")["addontitle"], "Mod");
	assert!(addon_info::parse("AddonInfo { AddonTitle }").is_empty());
}

#[test]
fn untitled_workshop_downloads_are_named_after_their_id() {
	let folder = TestFolder::with_files(&[("144042_legacy.bin", &raw_vpk(1, &[], b""))]);
	let mut vpk = AddonFile::open(folder.join("144042_legacy.bin")).unwrap();
	vpk.set_ws_id(steamworks::PublishedFileId(3727440139));
	assert_eq!(vpk.metadata().unwrap().title, "3727440139");
	assert_eq!(vpk.extracted_name, "3727440139");
}

#[test]
fn overwriting_keeps_the_existing_folder() {
	let folder = TestFolder::with_files(&[("addon/old.txt", b"old"), ("other/keep.txt", b"keep")]);
	assert_eq!(clear_existing(folder.join("addon"), &ExtractionOverwriteMode::Overwrite), folder.join("addon"));
	assert!(folder.join("addon/old.txt").exists());
	assert!(folder.join("other/keep.txt").exists());
}

#[test]
fn deleting_removes_only_the_existing_folder() {
	let folder = TestFolder::with_files(&[("addon/old.txt", b"old"), ("other/keep.txt", b"keep")]);
	assert_eq!(clear_existing(folder.join("addon"), &ExtractionOverwriteMode::Delete), folder.join("addon"));
	assert!(!folder.join("addon").exists());
	assert!(folder.join("other/keep.txt").exists());
}

#[test]
fn a_folder_that_cannot_be_cleared_gets_a_numbered_neighbour() {
	let folder = TestFolder::with_files(&[("addon", b"not a folder")]);
	assert_eq!(clear_existing(folder.join("addon"), &ExtractionOverwriteMode::Delete), folder.join("addon (1)"));
	for number in 1..=255 {
		fs::create_dir(folder.join(format!("addon ({number})"))).unwrap();
	}
	assert_eq!(clear_existing(folder.join("addon"), &ExtractionOverwriteMode::Delete), folder.join("addon (256)"));
	assert!(folder.join("addon").exists());
}

fn opened(path: &Path) -> AddonFile {
	let mut vpk = AddonFile::open(path).unwrap();
	vpk.entries().unwrap();
	vpk
}

#[test]
fn a_failed_or_cancelled_extraction_keeps_the_old_folder() {
	let entries = [RawEntry { length: 4, ..Default::default() }, RawEntry { name: "b", offset: 4, length: 4, ..Default::default() }];
	let content = raw_vpk(1, &entries, b"datadata");

	for (readable, keep_going) in [(content.len() - 4, true), (content.len(), false)] {
		let (_package, package) = TestFolder::vpk(&content);
		let vpk = opened(&package);
		fs::write(&package, &content[..readable]).unwrap();
		let folder = TestFolder::with_files(&[("addon/old.txt", b"old")]);
		let result = vpk.unpack_replacing(folder.join("addon"), Some(&ExtractionOverwriteMode::Delete), &|_| keep_going);
		assert!(result.is_err());
		assert_eq!(fs::read(folder.join("addon/old.txt")).unwrap(), b"old");
		assert_eq!(folder.read_dir().unwrap().count(), 1);
	}
}

#[test]
fn a_finished_extraction_replaces_the_old_folder() {
	let (_package, package) = TestFolder::vpk(&raw_vpk(1, &[RawEntry { length: 4, ..Default::default() }], b"data"));
	let folder = TestFolder::with_files(&[("addon/old.txt", b"old")]);
	let destination = opened(&package).unpack_replacing(folder.join("addon"), Some(&ExtractionOverwriteMode::Delete), &|_| true).unwrap();
	assert_eq!(destination, folder.join("addon"));
	assert!(!destination.join("old.txt").exists());
	assert_eq!(fs::read(destination.join("scripts/a.txt")).unwrap(), b"data");
	assert_eq!(folder.read_dir().unwrap().count(), 1);
}

#[test]
fn overwriting_mixes_the_new_files_into_the_old_folder() {
	let (_package, package) = TestFolder::vpk(&raw_vpk(1, &[RawEntry { length: 4, ..Default::default() }], b"data"));
	let folder = TestFolder::with_files(&[("addon/old.txt", b"old")]);
	let destination = opened(&package).unpack_replacing(folder.join("addon"), Some(&ExtractionOverwriteMode::Overwrite), &|_| true).unwrap();
	assert_eq!(destination, folder.join("addon"));
	assert!(destination.join("old.txt").exists());
	assert!(destination.join("scripts/a.txt").exists());
}

#[test]
fn a_local_addon_never_replaces_an_existing_folder() {
	let (_package, package) = TestFolder::vpk(&raw_vpk(1, &[RawEntry { length: 4, ..Default::default() }], b"data"));
	let folder = TestFolder::with_files(&[("workshop/keep.vpk", b"keep")]);
	let destination = opened(&package).unpack_replacing(folder.join("workshop"), None, &|_| true).unwrap();
	assert_eq!(destination, folder.join("workshop (1)"));
	assert_eq!(fs::read(folder.join("workshop/keep.vpk")).unwrap(), b"keep");
	assert_eq!(fs::read(destination.join("scripts/a.txt")).unwrap(), b"data");

	let destination = opened(&package).unpack_replacing(folder.join("new"), None, &|_| true).unwrap();
	assert_eq!(destination, folder.join("new"));
}

#[test]
fn only_workshop_addons_and_temporary_folders_are_replaced() {
	let (_package, package) = TestFolder::vpk(&raw_vpk(1, &[], b""));
	let temp = Path::new("temp");
	let mut addon = opened(&package);
	addon.id = None;
	assert!(!addon.may_replace(Path::new("addons/workshop"), temp));
	assert!(addon.may_replace(Path::new("temp/workshop"), temp));
	addon.set_ws_id(steamworks::PublishedFileId(5));
	assert!(addon.may_replace(Path::new("addons/workshop_5"), temp));
}
