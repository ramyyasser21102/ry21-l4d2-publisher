use std::{
	backtrace::Backtrace,
	fs::{self, File, OpenOptions},
	io,
	panic::PanicHookInfo,
	path::Path,
	sync::mpsc::{self, Sender},
};

use crate::{app_data, ignore};

pub enum LogMessage {
	Stdout(String),
	Stderr(String),
}

lazy_static! {
	static ref LOGS_DIR: std::path::PathBuf = {
		let mut logs = app_data!().temp_dir().to_path_buf();
		logs.push("logs");
		logs
	};
}

lazy_static! {
	pub static ref LOG_CHANNEL: Sender<LogMessage> = {
		let (tx, rx) = mpsc::channel();
		std::thread::spawn(move || {
			use std::io::Write;

			if let Err(err) = std::fs::create_dir_all(&*LOGS_DIR) {
				return std::eprintln!("Failed to create logs directory: {:#?}", err);
			}

			let mut stdout = match open_log(&LOGS_DIR, "stdout") {
				Ok(f) => f,
				Err(err) => return std::eprintln!("Failed to open stdout log file: {:#?}", err),
			};
			let mut stderr = match open_log(&LOGS_DIR, "stderr") {
				Ok(f) => f,
				Err(err) => return std::eprintln!("Failed to open stderr log file: {:#?}", err),
			};

			while let Ok(log) = rx.recv() {
				match log {
					LogMessage::Stdout(log) => {
						ignore! { stdout.write_all(log.as_bytes()) };
						ignore! { stdout.write_all(&[b'\n']) };
					}
					LogMessage::Stderr(log) => {
						ignore! { stderr.write_all(log.as_bytes()) };
						ignore! { stderr.write_all(&[b'\n']) };
					}
				}
			}
		});
		tx
	};
}

fn open_log(folder: &Path, name: &str) -> io::Result<File> {
	let log = folder.join(format!("{name}.log"));
	fs::rename(&log, folder.join(format!("{name}.previous.log"))).ok();
	OpenOptions::new().append(true).create(true).open(log)
}

#[macro_export]
macro_rules! println {
	($($arg:tt)*) => {
		let log = format!($($arg)*);
		if *crate::cli::CLI_MODE {
			std::eprintln!("{}", log);
		} else {
			std::println!("{}", &log);
			crate::ignore! { crate::logging::LOG_CHANNEL.send(crate::logging::LogMessage::Stdout(log)) };
		}
	};
}

#[macro_export]
macro_rules! eprintln {
	($($arg:tt)*) => {
		let log = format!($($arg)*);
		if *crate::cli::CLI_MODE {
			std::eprintln!("{}", log);
		} else {
			std::eprintln!("{}", &log);
			crate::ignore! { crate::logging::LOG_CHANNEL.send(crate::logging::LogMessage::Stderr(log)) };
		}
	};
}

pub fn panic(panic: &PanicHookInfo) {
	use std::io::Write;

	let backtrace = Backtrace::force_capture();

	if let Ok(mut f) = OpenOptions::new().append(true).create(true).open(LOGS_DIR.join("stderr.log")) {
		f.sync_data().ok();
		write!(f, "\n\n!!!!!!!!!!!!! PANIC !!!!!!!!!!!!!\n{}\n{}\n\n", panic, &backtrace).ok();
	}

	std::eprintln!("{}\n{}", panic, backtrace);
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::{io::Write, path::PathBuf};

	fn empty_folder(name: &str) -> PathBuf {
		let folder = std::env::temp_dir().join(format!("l4d2publisher_{name}_{}", std::process::id()));
		fs::remove_dir_all(&folder).ok();
		fs::create_dir_all(&folder).unwrap();
		folder
	}

	#[test]
	fn the_log_of_the_previous_run_is_kept() {
		let folder = empty_folder("previous_log");
		for run in ["first run", "second run"] {
			open_log(&folder, "stderr").unwrap().write_all(run.as_bytes()).unwrap();
		}
		open_log(&folder, "stderr").unwrap();
		assert_eq!(fs::read_to_string(folder.join("stderr.previous.log")).unwrap_or_default(), "second run");
		assert_eq!(fs::read_to_string(folder.join("stderr.log")).unwrap(), "");
		fs::remove_dir_all(folder).unwrap();
	}

	#[test]
	fn a_crash_message_is_not_written_over() {
		let folder = empty_folder("crash_message");
		let mut log = open_log(&folder, "stderr").unwrap();
		log.write_all(b"start\n").unwrap();
		OpenOptions::new().append(true).open(folder.join("stderr.log")).unwrap().write_all(b"crash\n").unwrap();
		log.write_all(b"later\n").unwrap();
		assert_eq!(fs::read_to_string(folder.join("stderr.log")).unwrap(), "start\ncrash\nlater\n");
		fs::remove_dir_all(folder).unwrap();
	}
}
