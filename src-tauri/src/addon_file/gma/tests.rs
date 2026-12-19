use std::{collections::BTreeMap, fs, path::Path};

use super::{
	super::{
		tests::{unpack, TestFolder},
		AddonError, AddonFile, Format,
	},
	files_to_pack, pack, whitelist, Description, Unpacked,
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

const COMPRESSED_GMA: &[u8] = &[
	0x5d, 0x00, 0x00, 0x01, 0x00, 0x68, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x23, 0x93, 0x44, 0x25, 0xc8, 0xa5,
	0xba, 0xe3, 0xce, 0xd1, 0xcd, 0x22, 0xaa, 0xc7, 0x43, 0xa3, 0xf0, 0x79, 0xbc, 0xbc, 0x42, 0xae, 0xba, 0xf0, 0xdb, 0x03,
	0x5a, 0xc7, 0x98, 0x11, 0x21, 0x40, 0x48, 0xd1, 0x1a, 0x86, 0xaa, 0x1a, 0x16, 0x7a, 0x50, 0xe7, 0x8f, 0x64, 0x0c, 0x93,
	0x5f, 0xc1, 0x70, 0x58, 0xd1, 0x2b, 0x02, 0xb7, 0xde, 0xc1, 0x53, 0xd4, 0xb4, 0xb9, 0xe3, 0x1b, 0x3c, 0x05, 0x01, 0x78,
	0x7f, 0x7d, 0x7f, 0x7a, 0xa8, 0x8a, 0xb4, 0xbf, 0xff, 0x78, 0xf0, 0x00, 0x00,
];

#[test]
fn reads_compressed_gmas_from_old_workshop_items() {
	let folder = TestFolder::with_files(&[("123_legacy.bin", COMPRESSED_GMA)]);
	let path = folder.join("123_legacy.bin");
	let mut addon = AddonFile::open(&path).unwrap();
	assert_eq!(addon.metadata().unwrap().title, "Old Title");
	assert_eq!(addon.entries().unwrap()["lua/a.lua"].size, 4);
	assert_eq!(unpack(&path).unwrap(), BTreeMap::from([("lua/a.lua".to_owned(), b"data".to_vec())]));
	assert!(Format::Gma.is_addon_file(&path));
	assert!(!Format::Vpk.is_addon_file(&path));
}

#[test]
fn unpacked_content_is_removed_after_use() {
	let folder = TestFolder::with_files(&[("old.bin", COMPRESSED_GMA)]);
	let unpacked = Unpacked::create(&folder.join("old.bin")).unwrap();
	let path = unpacked.to_path_buf();
	assert!(path.is_file());
	drop(unpacked);
	assert!(!path.exists());
}

#[test]
fn rejects_damaged_compressed_gmas() {
	let with_size = |size: u64| [&COMPRESSED_GMA[..5], &size.to_le_bytes(), &COMPRESSED_GMA[13..]].concat();
	for (index, content) in [COMPRESSED_GMA[..60].to_vec(), with_size(u64::MAX), with_size(1 << 40), with_size(5000), with_size(60)].iter().enumerate() {
		let folder = gma_file(content);
		assert!(unpack(&folder.join("addon.gma")).is_err(), "{index}");
	}
}
