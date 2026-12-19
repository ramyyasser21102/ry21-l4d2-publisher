use std::{collections::BTreeMap, fs, path::Path};

use super::{
	super::{
		tests::{unpack, TestFolder},
		AddonError, AddonFile,
	},
	files_to_pack, pack, whitelist, Description,
};

const DESCRIPTION: Description = Description {
	title: "My Tool",
	addon_type: "tool",
	tags: &["fun", "build"],
};

fn raw_gma(version: u8, files: &[(&str, i64)], data: &[u8]) -> Vec<u8> {
	let mut gma = b"GMAD".to_vec();
	gma.push(version);
	gma.extend([0; 16]);
	if version > 1 {
		gma.extend(b"needed\0also needed\0\0");
	}
	gma.extend(b"Old Title\0plain description\0Author Name\0");
	gma.extend(1i32.to_le_bytes());
	for (index, (path, size)) in files.iter().enumerate() {
		gma.extend((index as u32 + 1).to_le_bytes());
		gma.extend(path.as_bytes());
		gma.push(0);
		gma.extend(size.to_le_bytes());
		gma.extend(0u32.to_le_bytes());
	}
	gma.extend(0u32.to_le_bytes());
	gma.extend(data);
	gma
}

fn gma_file(content: &[u8]) -> TestFolder {
	TestFolder::with_files(&[("addon.gma", content)])
}

fn pack_folder(source: &Path, ignored: &[String]) -> Result<(TestFolder, BTreeMap<String, Vec<u8>>), AddonError> {
	let output = TestFolder::new();
	pack(source, &output.join("addon.gma"), &DESCRIPTION, ignored, &|_| true)?;
	let files = unpack(&output.join("addon.gma"))?;
	Ok((output, files))
}

#[test]
fn packed_files_unpack_unchanged() {
	let large = vec![7u8; 3 * 1024 * 1024];
	let files: &[(&str, &[u8])] = &[
		("lua/autorun/a.lua", b"first"),
		("lua/empty.lua", b""),
		("maps/two.dots.bsp", b"map"),
		("materials/large.vtf", &large),
	];
	let (_output, unpacked) = pack_folder(&TestFolder::with_files(files), &[]).unwrap();
	let expected: BTreeMap<String, Vec<u8>> = files.iter().map(|(path, content)| (path.to_string(), content.to_vec())).collect();
	assert_eq!(unpacked, expected);
}

#[test]
fn packing_lowercases_paths_and_skips_ignored_files() {
	let source = TestFolder::with_files(&[
		("addon.json", b"{}"),
		("addon.jpg", b"x"),
		("notes.psd", b"x"),
		("Lua/A.lua", b"a"),
		("lua/secret.lua", b"x"),
	]);
	let (_output, files) = pack_folder(&source, &["lua/secret.lua".to_owned()]).unwrap();
	assert_eq!(files.into_keys().collect::<Vec<_>>(), ["lua/a.lua"]);
}

#[test]
fn packing_refuses_files_the_game_does_not_allow() {
	let source = TestFolder::with_files(&[("lua/a.lua", b"a"), ("lua/a.exe", b"x"), ("notes.txt", b"x")]);
	let error = pack_folder(&source, &[]).err().unwrap();
	assert_eq!(error.to_string(), "ERR_FILES_NOT_ALLOWED:lua/a.exe, notes.txt");
}

#[test]
fn packing_stops_when_cancelled() {
	let source = TestFolder::with_files(&[("lua/a.lua", b"a")]);
	let output = TestFolder::new();
	let result = pack(&source, &output.join("addon.gma"), &DESCRIPTION, &[], &|_| false);
	assert!(matches!(result, Err(AddonError::Cancelled)));
}

#[test]
fn the_package_describes_the_addon_and_ends_with_its_checksum() {
	let source = TestFolder::with_files(&[("lua/a.lua", b"first"), ("lua/b.lua", b"second")]);
	let (output, _) = pack_folder(&source, &[]).unwrap();

	let mut addon = AddonFile::open(output.join("addon.gma")).unwrap();
	let metadata = addon.metadata().unwrap();
	assert_eq!(metadata.title, "My Tool");
	assert_eq!(metadata.addon_type.as_deref(), Some("tool"));
	assert!(addon.entries.is_none());
	assert_eq!(addon.entries().unwrap()["lua/a.lua"].crc, crc32fast::hash(b"first"));

	let content = fs::read(output.join("addon.gma")).unwrap();
	let (package, checksum) = content.split_at(content.len() - 4);
	assert_eq!(checksum, crc32fast::hash(package).to_le_bytes());
	let description = br#"{"description":"Description","tags":["fun","build"],"type":"tool"}"#;
	assert!(package.windows(description.len()).any(|bytes| bytes == description));
}

#[test]
fn a_title_cannot_break_the_package() {
	let source = TestFolder::with_files(&[("lua/a.lua", b"a")]);
	let output = TestFolder::new();
	let package = output.join("addon.gma");
	pack(&source, &package, &Description { title: "My\0 Tool", ..DESCRIPTION }, &[], &|_| true).unwrap();
	assert_eq!(unpack(&package).unwrap()["lua/a.lua"], b"a");
	assert_eq!(AddonFile::open(&package).unwrap().metadata().unwrap().title, "My Tool");
}

#[test]
fn reads_every_version() {
	for version in [1, 2, 3] {
		let folder = gma_file(&raw_gma(version, &[("lua/a.lua", 4), ("lua/b.lua", 2)], b"dataxy"));
		let files = unpack(&folder.join("addon.gma")).unwrap();
		assert_eq!(files["lua/a.lua"], b"data");
		assert_eq!(files["lua/b.lua"], b"xy");
		let mut addon = AddonFile::open(folder.join("addon.gma")).unwrap();
		assert_eq!(addon.metadata().unwrap().title, "Old Title");
		assert_eq!(addon.metadata().unwrap().addon_type, None);
	}
}

#[test]
fn rejects_files_that_are_not_usable_gmas() {
	let valid = raw_gma(3, &[("lua/a.lua", 4)], b"data");
	let broken = [
		raw_gma(4, &[], b""),
		valid[..4].to_vec(),
		valid[..40].to_vec(),
		valid[..valid.len() - 10].to_vec(),
		valid[..valid.len() - 2].to_vec(),
		raw_gma(3, &[("lua/a.lua", -1)], b"data"),
		raw_gma(3, &[("lua/a.lua", 4), ("lua/b.lua", i64::MAX)], b"data"),
	];
	for (index, content) in broken.iter().enumerate() {
		let folder = gma_file(content);
		assert!(matches!(unpack(&folder.join("addon.gma")), Err(AddonError::FormatError)), "{index}");
	}
}

#[test]
fn never_unpacks_outside_the_destination() {
	let files = [("../../evil.lua", 1), ("c:/evil.lua", 1), ("lua\\evil.lua", 1), ("lua/good.lua", 4)];
	let folder = gma_file(&raw_gma(3, &files, b"123good"));
	let unpacked = unpack(&folder.join("addon.gma")).unwrap();
	assert_eq!(unpacked, BTreeMap::from([("lua/good.lua".to_owned(), b"good".to_vec())]));
}

#[test]
fn allows_only_what_the_game_allows() {
	for allowed in [
		"lua/test.lua",
		"lua/a/b/test.lua",
		"materials/a.jpeg",
		"models/player.vtx",
		"gamemodes/sandbox/info.txt",
		"gamemodes/test/content/sound/a.wav",
		"gamemodes/test/content/models/player.vtx",
	] {
		assert!(whitelist::is_allowed(allowed), "{allowed}");
	}
	for refused in [
		"test.lua",
		"lua/test.exe",
		"materials/a.vvv",
		"models/player.sw.vtx",
		"gamemodes/test",
		"gamemodes/sandbox/nested/info.txt",
		"gamemodes/test/content/models/player.360.vtx",
	] {
		assert!(!whitelist::is_allowed(refused), "{refused}");
	}
}

#[test]
fn the_ignore_list_of_addon_json_is_followed() {
	let json = br#"{ "title": "x", "type": "tool", "tags": [], "ignore": ["lua/Tests/*", "*.txt"] }"#;
	let source = TestFolder::with_files(&[("addon.json", json), ("lua/a.lua", b"a"), ("lua/Tests/b.lua", b"x"), ("todo.txt", b"x")]);
	assert_eq!(files_to_pack(&source, &[]).unwrap().into_keys().collect::<Vec<_>>(), ["lua/a.lua"]);

	fs::write(source.join("addon.json"), r#"{ "title": "x" }"#).unwrap();
	assert!(matches!(files_to_pack(&source, &[]), Err(AddonError::NotAllowed(files)) if files == ["todo.txt"]));

	fs::write(source.join("addon.json"), "{ ignore").unwrap();
	assert!(matches!(files_to_pack(&source, &[]), Err(AddonError::InvalidAddonJson(_))));
}
