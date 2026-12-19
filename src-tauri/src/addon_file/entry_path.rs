pub(super) fn is_unsafe_entry_path(path: &str) -> bool {
	if path.is_empty() {
		return true;
	}
	if path.bytes().any(|b| b == 0 || b == b':' || b == b'\\') {
		return true;
	}
	if path.starts_with('/') {
		return true;
	}
	for segment in path.split('/') {
		if segment.is_empty() || segment == "." || segment == ".." || segment != segment.trim() {
			return true;
		}
	}
	false
}

#[cfg(test)]
mod tests {
	use super::is_unsafe_entry_path;

	#[test]
	fn rejects_absolute_unix() {
		assert!(is_unsafe_entry_path("/etc/passwd"));
		assert!(is_unsafe_entry_path("/"));
	}

	#[test]
	fn rejects_absolute_windows_root() {
		assert!(is_unsafe_entry_path(
			"\\Program Files (x86)\\Steam\\steamapps\\common\\Left 4 Dead 2\\left4dead2\\lua\\bin\\evil.dll"
		));
		assert!(is_unsafe_entry_path("\\evil.dll"));
	}

	#[test]
	fn rejects_embedded_backslash() {
		assert!(is_unsafe_entry_path(
			"Program Files (x86)\\Steam\\steamapps\\common\\Left 4 Dead 2\\left4dead2\\lua\\bin\\haha.dll"
		));
		assert!(is_unsafe_entry_path("lua\\autorun\\evil.lua"));
		assert!(is_unsafe_entry_path("foo\\bar"));
	}

	#[test]
	fn rejects_segment_whitespace() {
		assert!(is_unsafe_entry_path(" Files (x86)/Steam/foo"));
		assert!(is_unsafe_entry_path("lua/ autorun/foo.lua"));
		assert!(is_unsafe_entry_path("lua/autorun /foo.lua"));
		assert!(is_unsafe_entry_path("\tfoo/bar"));
	}

	#[test]
	fn rejects_drive_letter() {
		assert!(is_unsafe_entry_path("C:\\evil.dll"));
		assert!(is_unsafe_entry_path("c:evil.dll"));
		assert!(is_unsafe_entry_path("file.txt:stream"));
	}

	#[test]
	fn rejects_unc_and_long_paths() {
		assert!(is_unsafe_entry_path("\\\\server\\share\\evil"));
		assert!(is_unsafe_entry_path("\\\\?\\C:\\evil"));
	}

	#[test]
	fn rejects_parent_traversal() {
		assert!(is_unsafe_entry_path("../etc/passwd"));
		assert!(is_unsafe_entry_path("..\\evil.dll"));
		assert!(is_unsafe_entry_path("foo/../../bar"));
		assert!(is_unsafe_entry_path("foo\\..\\bar"));
		assert!(is_unsafe_entry_path(".."));
	}

	#[test]
	fn rejects_current_dir_segments() {
		assert!(is_unsafe_entry_path("./foo"));
		assert!(is_unsafe_entry_path("foo/./bar"));
		assert!(is_unsafe_entry_path("."));
	}

	#[test]
	fn rejects_empty_or_null() {
		assert!(is_unsafe_entry_path(""));
		assert!(is_unsafe_entry_path("foo\0bar"));
		assert!(is_unsafe_entry_path("foo//bar"));
	}

	#[test]
	fn accepts_normal_entries() {
		assert!(!is_unsafe_entry_path("lua/autorun/foo.lua"));
		assert!(!is_unsafe_entry_path("materials/models/foo.vmt"));
		assert!(!is_unsafe_entry_path("addon.json"));
		assert!(!is_unsafe_entry_path("foo..bar/baz"));
	}
}
