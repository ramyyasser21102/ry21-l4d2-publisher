const OLD_DEFAULTS = { neutral: 0x006dc7, success: 0x30a661, error: 0xa80000 };
const DEFAULTS = { neutral: 0xa6b65c, success: 0x829c59, error: 0xa63830 };

const MIN_LUMINANCE_FOR_DARK_TEXT = 0.18;

export function themeColor(name, savedColor) {
	return savedColor === OLD_DEFAULTS[name] ? DEFAULTS[name] : savedColor;
}

function luminance(color) {
	const [r, g, b] = [color >>> 16, color >>> 8, color].map(channel => {
		const value = (channel & 0xff) / 255;
		return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
	});
	return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function readableTextOn(color) {
	return luminance(color) > MIN_LUMINANCE_FOR_DARK_TEXT ? 'var(--text-on-light)' : 'var(--text-on-dark)';
}
