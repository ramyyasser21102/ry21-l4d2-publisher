const RE_DELIMITERS = /(?:, *|\n+|\t+| +)/g;
const RE_WORKSHOP_ID = /^(\d+)|(?:https?:\/\/(?:www\.)?steamcommunity\.com\/(?:sharedfiles\/filedetails|workshop(?:\/filedetails)?)(?:\/?.*(?:\?|&)id=(\d+)(?=$|&)|\/(\d+)$))/gmi;

export function workshopIds(text) {
	const matches = [...text.trim().replace(RE_DELIMITERS, '\n').matchAll(RE_WORKSHOP_ID)];
	const ids = matches.map(match => parseInt(match[1] ?? match[2] ?? match[3])).filter(id => id > 0);
	return [...new Set(ids)];
}
