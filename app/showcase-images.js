export const NO_IMAGE_CHANGES = { added: [], replaced: {}, removed: [] };

export function imagesRequest(images, { added, replaced, removed }) {
	const existing = images ?? [];
	const request = {
		add: added.map(({ path }) => path),
		replace: existing.filter(({ url }) => url in replaced).map(({ index, url }) => ({ index, url, path: replaced[url].path })),
		remove: existing.filter(({ url }) => removed.includes(url)).map(({ index, url }) => ({ index, url })),
	};
	return Object.values(request).some(changes => changes.length > 0) ? request : undefined;
}

export function withoutMissing({ added, replaced, removed }, images) {
	const exists = url => images.some(image => image.url === url);
	return {
		added,
		replaced: Object.fromEntries(Object.entries(replaced).filter(([url]) => exists(url))),
		removed: removed.filter(exists),
	};
}
