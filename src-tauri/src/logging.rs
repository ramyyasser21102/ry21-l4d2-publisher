use std::{
	backtrace::Backtrace,
	fs::{self, File, OpenOptions},
	io::Write,
	panic::PanicHookInfo,
	path::{Path, PathBuf},
};

use parking_lot::Mutex;

use crate::appdata::now_in_seconds;

const LOG_NAME: &str = "workshop-publisher.log";
const PREVIOUS_LOG_NAME: &str = "workshop-publisher.previous.log";

pub static LOG: Mutex<LogFile> = parking_lot::const_mutex(LogFile { open: None });

pub enum Level {
	Info,
	Warn,
	Error,
	Crash,
}
impl Level {
	fn name(&self) -> &'static str {
		match self {
			Level::Info => "INFO",
			Level::Warn => "WARN",
			Level::Error => "ERROR",
			Level::Crash => "CRASH",
		}
	}
}

#[derive(Default)]
pub struct LogFile {
	open: Option<(PathBuf, File)>,
}

impl LogFile {
	pub fn save_to(&mut self, folder: Option<PathBuf>) {
		if folder.is_some() && self.open.as_ref().map(|(current, _)| current) == folder.as_ref() {
			return;
		}
		self.open = folder.and_then(|folder| open_log(&folder).ok().map(|file| (folder, file)));
	}

	pub fn is_saving(&self) -> bool {
		self.open.is_some()
	}

	pub fn write(&mut self, level: Level, text: &str) {
		if let Some((_, file)) = &mut self.open {
			if file.write_all(line(level, text).as_bytes()).is_err() {
				self.open = None;
			}
		}
	}
}

fn open_log(folder: &Path) -> std::io::Result<File> {
	let log = folder.join(LOG_NAME);
	fs::rename(&log, folder.join(PREVIOUS_LOG_NAME)).ok();
	OpenOptions::new().append(true).create(true).open(log)
}

fn line(level: Level, text: &str) -> String {
	format!("{} {} {}\n", readable_time(now_in_seconds()), level.name(), text.trim())
}

fn readable_time(seconds: u64) -> String {
	let days = seconds / 86400 + 719_468;
	let era = days / 146_097;
	let day_of_era = days % 146_097;
	let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
	let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
	let shifted_month = (5 * day_of_year + 2) / 153;
	let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
	let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
	let year = year_of_era + era * 400 + u64::from(month <= 2);
	format!("{year}-{month:02}-{day:02} {:02}:{:02}:{:02}Z", seconds / 3600 % 24, seconds / 60 % 60, seconds % 60)
}

#[macro_export]
macro_rules! log {
	($level:ident, $($arg:tt)*) => {{
		let log = format!($($arg)*);
		std::eprintln!("{}", log);
		if !*$crate::cli::CLI_MODE {
			$crate::logging::LOG.lock().write($crate::logging::Level::$level, &log);
		}
	}};
}

#[macro_export]
macro_rules! println {
	($($arg:tt)*) => {
		$crate::log!(Info, $($arg)*)
	};
}

#[macro_export]
macro_rules! eprintln {
	($($arg:tt)*) => {
		$crate::log!(Error, $($arg)*)
	};
}

#[tauri::command]
pub fn is_saving_logs() -> bool {
	LOG.lock().is_saving()
}

pub fn panic(panic: &PanicHookInfo) {
	let message = format!("{panic}\n{}", Backtrace::force_capture());
	std::eprintln!("{message}");

	let folder = std::env::temp_dir().join("workshop-publisher/logs");
	match LOG.try_lock() {
		Some(mut log) => save_crash(&mut log, &message, &folder),
		None => save_crash(&mut LogFile::default(), &message, &folder),
	}
}

fn save_crash(log: &mut LogFile, message: &str, folder: &Path) {
	log.write(Level::Crash, message);
	if log.is_saving() {
		return;
	}
	fs::create_dir_all(folder).ok();
	if let Ok(mut file) = OpenOptions::new().append(true).create(true).open(folder.join("crash.log")) {
		file.write_all(line(Level::Crash, message).as_bytes()).ok();
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn empty_folder(name: &str) -> PathBuf {
		let folder = std::env::temp_dir().join(format!("l4d2publisher_{name}_{}", std::process::id()));
		fs::remove_dir_all(&folder).ok();
		fs::create_dir_all(&folder).unwrap();
		folder
	}

	fn texts(folder: &Path, name: &str) -> Vec<String> {
		let content = fs::read_to_string(folder.join(name)).unwrap_or_default();
		content.lines().map(|line| line.split_once("Z ").map_or(line, |(_, text)| text).to_owned()).collect()
	}

	#[test]
	fn the_time_is_readable() {
		assert_eq!(readable_time(0), "1970-01-01 00:00:00Z");
		assert_eq!(readable_time(951_782_400), "2000-02-29 00:00:00Z");
		assert_eq!(readable_time(1_798_761_599), "2026-12-31 23:59:59Z");
	}

	#[test]
	fn every_line_has_a_time_and_a_type() {
		let folder = empty_folder("log_types");
		let mut log = LogFile::default();
		log.save_to(Some(folder.clone()));
		assert!(log.is_saving());
		for level in [Level::Info, Level::Warn, Level::Error, Level::Crash] {
			log.write(level, "text");
		}
		assert_eq!(texts(&folder, LOG_NAME), ["INFO text", "WARN text", "ERROR text", "CRASH text"]);
		assert!(fs::read_to_string(folder.join(LOG_NAME)).unwrap().starts_with("20"));
		fs::remove_dir_all(folder).unwrap();
	}

	#[test]
	fn nothing_is_saved_when_logs_are_off() {
		let folder = empty_folder("log_off");
		let mut log = LogFile::default();
		log.write(Level::Info, "before");
		log.save_to(Some(folder.clone()));
		log.write(Level::Info, "on");
		log.save_to(None);
		log.write(Level::Info, "off");
		assert!(!log.is_saving());
		assert_eq!(texts(&folder, LOG_NAME), ["INFO on"]);
		fs::remove_dir_all(folder).unwrap();
	}

	#[test]
	fn only_a_new_run_replaces_the_previous_log() {
		let folder = empty_folder("log_previous");
		for run in ["first", "second", "third"] {
			let mut log = LogFile::default();
			log.save_to(Some(folder.clone()));
			log.write(Level::Info, run);
			log.save_to(Some(folder.clone()));
			log.write(Level::Info, "same run");
		}
		assert_eq!(texts(&folder, PREVIOUS_LOG_NAME), ["INFO second", "INFO same run"]);
		assert_eq!(texts(&folder, LOG_NAME), ["INFO third", "INFO same run"]);
		fs::remove_dir_all(folder).unwrap();
	}

	#[test]
	fn a_crash_is_saved_with_logs_on_and_off() {
		let folder = empty_folder("log_crash");
		let temporary = folder.join("temporary/logs");
		let mut log = LogFile::default();
		save_crash(&mut log, "first", &temporary);
		save_crash(&mut log, "second", &temporary);
		log.save_to(Some(folder.clone()));
		save_crash(&mut log, "third", &temporary);
		assert_eq!(texts(&temporary, "crash.log"), ["CRASH first", "CRASH second"]);
		assert_eq!(texts(&folder, LOG_NAME), ["CRASH third"]);
		fs::remove_dir_all(folder).unwrap();
	}

	#[test]
	fn a_missing_folder_is_reported_and_used_when_it_returns() {
		let folder = empty_folder("log_missing");
		fs::remove_dir_all(&folder).unwrap();
		let mut log = LogFile::default();
		log.save_to(Some(folder.clone()));
		assert!(!log.is_saving());
		assert!(!folder.exists());
		fs::create_dir_all(&folder).unwrap();
		log.save_to(Some(folder.clone()));
		assert!(log.is_saving());
		fs::remove_dir_all(folder).ok();
	}
}
