export function textDirection(locale) {
	return locale?.split('-')[0] === 'ar' ? 'rtl' : 'ltr';
}

export function formattingLocale(locale) {
	if (locale === 'kr') return 'ko';
	return textDirection(locale) === 'rtl' ? `${locale}-u-nu-latn` : locale;
}
