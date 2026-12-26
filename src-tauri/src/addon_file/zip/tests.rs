use std::{collections::BTreeMap, path::PathBuf};

use super::{
	super::{
		tests::{unpack, TestFolder},
		AddonError, AddonFile, Format,
	},
	cloud_name, content_folder, pack,
};

struct RawEntry<'a> {
	name: &'a str,
	content: &'a [u8],
	method: u16,
	local_extra: &'a [u8],
}
impl Default for RawEntry<'_> {
	fn default() -> Self {
		Self {
			name: "models\\a.mdl",
			content: b"data",
			method: 0,
			local_extra: b"",
		}
	}
}

fn raw_zip(entries: &[RawEntry]) -> Vec<u8> {
	let fields = |entry: &RawEntry, extra_length: u16| {
		let size = (entry.content.len() as u32).to_le_bytes();
		let mut fields = vec![10, 0, 0, 0];
		fields.extend(entry.method.to_le_bytes());
		fields.extend([0; 4]);
		fields.extend(crc32fast::hash(entry.content).to_le_bytes());
		fields.extend(size);
		fields.extend(size);
		fields.extend((entry.name.len() as u16).to_le_bytes());
		fields.extend(extra_length.to_le_bytes());
		fields
	};

	let mut zip = Vec::new();
	let mut directory = Vec::new();
	for entry in entries {
		let offset = zip.len() as u32;
		zip.extend(b"PK\x03\x04");
		zip.extend(fields(entry, entry.local_extra.len() as u16));
		zip.extend(entry.name.as_bytes());
		zip.extend(entry.local_extra);
		zip.extend(entry.content);

		directory.extend(b"PK\x01\x02\x14\x00");
		directory.extend(fields(entry, 0));
		directory.extend([0; 10]);
		directory.extend(offset.to_le_bytes());
		directory.extend(entry.name.as_bytes());
	}
	let directory_start = zip.len() as u32;
	zip.extend(&directory);
	zip.extend(b"PK\x05\x06\0\0\0\0");
	zip.extend((entries.len() as u16).to_le_bytes());
	zip.extend((entries.len() as u16).to_le_bytes());
	zip.extend((directory.len() as u32).to_le_bytes());
	zip.extend(directory_start.to_le_bytes());
	zip.extend([32, 0]);
	zip.extend(b"XZP1 0");
	zip.extend([0; 26]);
	zip
}

fn saved(content: &[u8]) -> (TestFolder, PathBuf) {
	let folder = TestFolder::with_files(&[("addon.zip", content)]);
	let path = folder.join("addon.zip");
	(folder, path)
}

#[test]
fn packs_the_same_bytes_as_source_filmmaker() {
	let source = TestFolder::with_files(&[("Models/Empty.mdl", b"model"), ("models/empty.vvd", b""), ("notes.psd", b"x")]);
	let output = TestFolder::new();
	let package = output.join("addon.zip");

	pack(&source, &package, &[], &|_| true).unwrap();

	let expected = raw_zip(&[
		RawEntry { name: "models\\empty.mdl", content: b"model", ..Default::default() },
		RawEntry { name: "models\\empty.vvd", content: b"", ..Default::default() },
	]);
	assert_eq!(std::fs::read(&package).unwrap(), expected);
}

#[test]
fn packed_files_unpack_unchanged() {
	let large = vec![7u8; 3 * 1024 * 1024];
	let files: &[(&str, &[u8])] = &[
		("elements/sessions/my shot.dmx", b"session"),
		("materials/large.vtf", &large),
		("models/empty.vvd", b""),
		("scripts/sfm/.hidden", b"script"),
	];
	let source = TestFolder::with_files(files);
	let output = TestFolder::new();
	let package = output.join("addon.zip");

	pack(&source, &package, &[], &|_| true).unwrap();

	let expected: BTreeMap<String, Vec<u8>> = files.iter().map(|(path, content)| (path.to_string(), content.to_vec())).collect();
	assert_eq!(unpack(&package).unwrap(), expected);
}

#[test]
fn packing_stops_when_cancelled() {
	let source = TestFolder::with_files(&[("models/a.mdl", b"data")]);
	let output = TestFolder::new();
	assert!(matches!(pack(&source, &output.join("addon.zip"), &[], &|_| false), Err(AddonError::Cancelled)));
}

#[test]
fn reads_uncompressed_zips_from_other_programs() {
	let (_folder, path) = saved(&raw_zip(&[
		RawEntry { name: "models/", content: b"", ..Default::default() },
		RawEntry { name: "models/a.mdl", local_extra: b"extra", ..Default::default() },
	]));
	assert_eq!(unpack(&path).unwrap(), BTreeMap::from([("models/a.mdl".to_owned(), b"data".to_vec())]));
}

#[test]
fn compressed_zips_are_refused() {
	let (_folder, path) = saved(&raw_zip(&[RawEntry { method: 8, ..Default::default() }]));
	assert!(matches!(unpack(&path), Err(AddonError::Compressed)));
}

#[test]
fn broken_zips_are_refused() {
	let valid = raw_zip(&[RawEntry::default()]);
	let mut cut_off_data = valid.clone();
	cut_off_data.drain(40..44);
	let mut wrong_size = valid.clone();
	let central = valid.windows(4).position(|bytes| bytes == b"PK\x01\x02").unwrap();
	wrong_size[central + 20..central + 28].fill(0xff);

	for (content, name) in [(&valid[..valid.len() - 60], "no end"), (&cut_off_data, "cut off"), (&wrong_size, "wrong size")] {
		let (_folder, path) = saved(content);
		assert!(matches!(unpack(&path), Err(AddonError::FormatError)), "{name}");
	}
	let (_folder, text) = saved(b"hello, this is text");
	assert!(matches!(unpack(&text), Err(AddonError::InvalidHeader)));
}

#[test]
fn never_unpacks_outside_the_destination() {
	let names = ["..\\..\\evil.py", "c:\\evil.py", "\\evil.py", "scripts\\good.py"];
	let (_folder, path) = saved(&raw_zip(&names.map(|name| RawEntry { name, ..Default::default() })));
	let paths: Vec<String> = unpack(&path).unwrap().into_keys().collect();
	assert_eq!(paths, ["scripts/good.py"]);
}

#[test]
fn zips_are_named_after_their_file() {
	let (_folder, path) = saved(&raw_zip(&[RawEntry::default()]));
	assert!(Format::Zip.is_addon_file(&path));
	assert_eq!(AddonFile::open(&path).unwrap().metadata().unwrap().title, "addon");
}

#[test]
fn the_main_folder_is_chosen_like_source_filmmaker_does() {
	let folder = |paths: &[&'static str]| content_folder(paths.iter().copied()).map_err(|error| error.to_string());
	assert_eq!(folder(&["materials/a.vmt", "models/a.mdl"]), Ok("models"));
	assert_eq!(folder(&["elements/sessions/a.dmx", "maps/a.bsp", "models/a.mdl"]), Ok("elements"));
	assert_eq!(folder(&["materials/a.vmt", "particles/a.pcf"]), Ok("particles"));
	assert_eq!(folder(&["Materials/a.vmt", "readme.md"]), Ok("materials"));
	assert_eq!(
		folder(&["my_addon/models/a.mdl", "models"]),
		Err("ERR_NO_CONTENT_FOLDER:elements, maps, models, particles, sound, scripts, materials".to_owned())
	);
}

#[test]
fn cloud_names_look_like_the_ones_from_source_filmmaker() {
	let name = cloud_name("models");
	let id = name.strip_prefix("models/").and_then(|name| name.strip_suffix(".zip")).unwrap();
	let parts: Vec<usize> = id.split('-').map(str::len).collect();
	assert_eq!(parts, [8, 4, 4, 4, 12]);
	assert!(id.chars().all(|char| char == '-' || char.is_ascii_digit() || ('a'..='f').contains(&char)));
	assert_ne!(name, cloud_name("models"));
}
