use std::io::Write;

use byteorder::WriteBytesExt;

pub fn decode_text(bytes: &[u8]) -> String {
	if let Some((encoding, _)) = encoding_rs::Encoding::for_bom(bytes) {
		return encoding.decode(bytes).0.into_owned();
	}
	match std::str::from_utf8(bytes) {
		Ok(text) => text.to_owned(),
		Err(_) => {
			let mut detector = chardetng::EncodingDetector::new();
			detector.feed(bytes, true);
			detector.guess(None, false).decode(bytes).0.into_owned()
		}
	}
}

pub trait NTStringWriter: Write {
	fn write_nt_string<S: AsRef<str>>(&mut self, str: S) -> Result<(), std::io::Error> {
		self.write_all(str.as_ref().as_bytes())?;
		self.write_u8(0)?;
		Ok(())
	}
}
impl NTStringWriter for Vec<u8> {}
