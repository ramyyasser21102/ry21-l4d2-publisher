// Glob matching: https://github.com/garrynewman/bootil/blob/beb4cec8ad29533965491b767b177dc549e62d23/src/3rdParty/globber.cpp

pub const DEFAULT_IGNORE: &[&str] = &[
	".git/*",
	"*.psd",
	"*.pdn",
	"*.xcf",
	"*.kra",
	"*.svn",
	"*.ini",
	"*.rtf",
	"*.pdf",
	"*.log",
	"*.prt",
	"*.vmf",
	"*.vmx",
	".DS_Store",
	".gitignore",
	".gitmodules",
	".gitattributes",
	".vscode/*",
	".github/*",
	".vs/*",
	".editorconfig",
	"LICENSE",
	"LICENSE.*",
	"license",
	"license.*",
	"README",
	"README.*",
	"readme",
	"readme.*",
	"thumbs.db",
	"desktop.ini",
	"models/*.sw.vtx",
	"models/*.360.vtx",
	"models/*.xbox.vtx",
];

const WILD_BYTE: u8 = b'*';
const QUESTION_BYTE: u8 = b'?';

pub(super) fn globber(wild: &str, str: &str) -> bool {
	let wild = wild.as_bytes();
	let path = str.as_bytes();

	let mut w = 0usize;
	let mut s = 0usize;
	let mut star_w: Option<usize> = None;
	let mut star_s = 0usize;

	while s < path.len() {
		if w < wild.len() && wild[w] == WILD_BYTE {
			star_w = Some(w);
			star_s = s;
			w += 1;
		} else if w < wild.len() && (wild[w] == QUESTION_BYTE || wild[w] == path[s]) {
			w += 1;
			s += 1;
		} else if let Some(sw) = star_w {
			w = sw + 1;
			star_s += 1;
			s = star_s;
		} else {
			return false;
		}
	}

	while w < wild.len() && wild[w] == WILD_BYTE {
		w += 1;
	}

	w == wild.len()
}

pub fn filter_default_ignored(str: &str) -> bool {
	let file_name = str.rsplit('/').next();
	!DEFAULT_IGNORE
		.iter()
		.any(|glob| globber(glob, str) || (!glob.contains(['*', '/']) && file_name == Some(*glob)))
}

/// Check if a path is ignored by a list of custom globs
pub fn is_ignored(str: &str, ignore: &[String]) -> bool {
	if ignore.is_empty() {
		return false;
	}

	for glob in ignore {
		if globber(glob, str) {
			return true;
		}
	}

	false
}

#[test]
fn test_ignore() {
	let ignored: &'static [&'static str] = &[
		".git/index",
		".git/info/exclude",
		".git/logs/head",
		".git/logs/refs/heads/4.0.0",
		".git/logs/refs/heads/master",
		".git/logs/refs/remotes/origin/4.0.0",
		".git/logs/refs/remotes/origin/cracker",
		".git/logs/refs/remotes/origin/cracker-no-minigames",
		".git/logs/refs/remotes/origin/master",
		".git/objects/00/007c75922055623f4177467fd50a7d573c2c86",
		"blah.psd",
		"some/location/blah.psd",
		"some/blah/blah.pdn",
		"hi.xcf",
	];

	for ignored in ignored {
		assert!(!filter_default_ignored(ignored));
	}

	let default_ignore: Vec<String> = DEFAULT_IGNORE.iter().cloned().map(|x| x.to_string()).collect();
	for ignored in ignored {
		assert!(is_ignored(ignored, &default_ignore));
	}

	assert!(is_ignored("lol.txt", &["lol.txt".to_string()]));
	assert!(is_ignored("scripts/hello.nut", &["scripts/*.nut".to_string()]));
	assert!(is_ignored("scripts/hello.nut", &["scripts/*".to_string()]));
	assert!(!is_ignored("lol.txt", &[]));
}

#[test]
fn test_globber_no_oob() {
	assert!(!globber("LICENSE", "LICENSE.bak"));
	assert!(!globber(".gitignore", ".gitignore.bak"));
	assert!(!globber("a", "abcdef"));
	assert!(globber("LICENSE", "LICENSE"));

	assert!(filter_default_ignored(".gitignore.bak"));
	assert!(filter_default_ignored("thumbs.db.bak"));
	assert!(!filter_default_ignored(".gitignore"));
	assert!(!filter_default_ignored("thumbs.db"));

	assert!(!is_ignored("LICENSE.bak", &["LICENSE".to_string()]));
	assert!(is_ignored("LICENSE", &["LICENSE".to_string()]));
}

#[test]
fn junk_files_are_ignored_in_every_folder() {
	for junk in ["materials/thumbs.db", "models/.DS_Store", "a/b/.gitignore"] {
		assert!(!filter_default_ignored(junk), "{junk}");
	}
	for kept in ["materials/license.vmt", "materials/thumbs.db.vmt", "scripts/readme.nut"] {
		assert!(filter_default_ignored(kept), "{kept}");
	}
}
