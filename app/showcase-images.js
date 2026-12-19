export const NO_IMAGE_CHANGES = { added: [], replaced: {}, removed: [] };

export function withKeys(images) {
	return images.map((image, position) => {
		const earlierCopies = images.slice(0, position).filter(({ url }) => url === image.url).length;
		return { ...image, key: `${image.url}#${earlierCopies}` };
	});
}

export function imagesRequest(images, { added, replaced, removed }) {
	const existing = images ?? [];
	const request = {
		add: added.map(({ path }) => path),
		replace: existing.filter(({ key }) => key in replaced).map(({ index, url, key }) => ({ index, url, path: replaced[key].path })),
		remove: existing.filter(({ key }) => removed.includes(key)).map(({ index, url }) => ({ index, url })),
	};
	return Object.values(request).some(changes => changes.length > 0) ? request : undefined;
}

export function withoutMissing({ added, replaced, removed }, images) {
	const exists = key => images.some(image => image.key === key);
	return {
		added,
		replaced: Object.fromEntries(Object.entries(replaced).filter(([key]) => exists(key))),
		removed: removed.filter(exists),
	};
}
