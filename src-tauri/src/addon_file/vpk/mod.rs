pub mod addon_info;

mod read;
pub use read::read_header;

mod write;
pub use write::pack;

const VPK_SIGNATURE: u32 = 0x55AA1234;
const STORED_IN_SAME_FILE: u16 = 0x7FFF;
const ENTRY_END: u16 = 0xFFFF;
const EMPTY_TEXT: &str = " ";

pub const ADDON_INFO: &str = "addoninfo.txt";

const CONTENT_TYPES: &[&str] = &[
	"Campaign",
	"Map",
	"Survivor",
	"BossInfected",
	"CommonInfected",
	"WeaponModel",
	"Weapon",
	"Skin",
	"Prop",
	"Prefab",
	"Sound",
	"Music",
	"Spray",
	"BackgroundMovie",
	"Script",
];
