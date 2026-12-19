export function toggleTag(tags, group, tag) {
	const others = tags.filter(chosen => chosen !== tag);
	if (group.limit === 1) return [...others.filter(chosen => !group.tags.includes(chosen)), tag];
	if (tags.includes(tag)) return others;
	return isFull(tags, group) ? tags : [...tags, tag];
}

export function isFull(tags, group) {
	return group.limit !== null && tags.filter(tag => group.tags.includes(tag)).length >= group.limit;
}

export function knownTags(tags, groups) {
	const known = new Map(groups.flatMap(group => group.tags).map(tag => [tag.toLowerCase(), tag]));
	return tags.map(tag => known.get(tag.toLowerCase())).filter(Boolean);
}

export function hasNeededTags(tags, groups) {
	return tags.length > 0 && groups.every(group => !group.required || group.tags.some(tag => tags.includes(tag)));
}
