mod compressed;
pub use compressed::{is_compressed_gma, Unpacked};

mod read;

mod write;
pub use write::{check_allowed, files_to_pack, pack};

mod whitelist;

#[cfg(test)]
mod tests;

pub const SIGNATURE: &[u8; 4] = b"GMAD";
const VERSION: u8 = 3;

pub struct Description<'a> {
	pub title: &'a str,
	pub addon_type: &'a str,
	pub tags: &'a [&'a str],
}
