use std::path::Path;

#[inline]
pub fn has_extension<P: AsRef<Path>, S: AsRef<str>>(path: P, extension: S) -> bool {
	path.as_ref()
		.extension()
		.map(|x| x.to_str().map(|x| x.eq_ignore_ascii_case(extension.as_ref())).unwrap_or(false))
		.unwrap_or(false)
}

pub fn open<P: AsRef<Path>>(path: P) {
	let path = path.as_ref();
	if opener::open(path).is_err() {
		message_dialog("File", path.to_string_lossy().into_owned());
	}
}

fn message_dialog(title: &str, message: String) {
	if *crate::cli::CLI_MODE {
		eprintln!("{}: {}", title, message);
	} else {
		use tauri_plugin_dialog::DialogExt;
		crate::webview!().window().dialog().message(message).title(title).show(|_| {});
	}
}

pub fn open_file_location<P: AsRef<Path>>(path: P) {
	let path = dunce::canonicalize(path.as_ref()).unwrap_or_else(|_| path.as_ref().to_path_buf());

	if opener::reveal(&path).is_err() {
		message_dialog("File Location", path.display().to_string());
	}
}
