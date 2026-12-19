const VIDEO_ID = /^[\w-]{11}$/;
const YOUTUBE_HOSTS = ['youtube.com', 'www.youtube.com', 'm.youtube.com', 'music.youtube.com'];

export function showcaseItems(loaded) {
	return loaded.map((item, position) => {
		const earlierCopies = loaded.slice(0, position).filter(({ url }) => url === item.url).length;
		return { ...item, key: `${item.url}#${earlierCopies}` };
	});
}

let newItems = 0;
export function newItem(kind, content) {
	return { key: `new#${++newItems}`, kind, content };
}

const isNew = ({ index }) => index === undefined;
const isImage = ({ kind }) => kind === 'image';
const remaining = items => items.filter(({ removed }) => !removed);

function inSteamOrder(items) {
	const wanted = remaining(items);
	const images = wanted.filter(isImage);
	const videos = wanted.filter(item => !isImage(item));
	const places = wanted.filter(item => !isNew(item)).sort((a, b) => a.index - b.index);
	return [...places.map(place => (isImage(place) ? images : videos).shift()), ...images, ...videos];
}

export function imagesRequest(loaded, items) {
	const wanted = inSteamOrder(items);
	const isSame = wanted.length === (loaded?.length ?? 0) && wanted.every(({ index, content }, position) => index === position && !content);
	if (isSame) return undefined;
	return {
		expected: loaded?.map(({ url }) => url) ?? null,
		items: wanted.map(({ index, content }) => ({
			...(index !== undefined && { index }),
			...(content?.path && { path: content.path }),
			...(content?.video && { video: content.video }),
		})),
	};
}

export function changeCounts(items) {
	const wanted = inSteamOrder(items);
	const order = wanted.map(({ index }) => index ?? Infinity);
	return {
		added: wanted.filter(isNew).length,
		replaced: wanted.filter(item => !isNew(item) && item.content).length,
		removed: items.length - wanted.length,
		moved: order.some((index, position) => index < order[position - 1]),
	};
}

export function moveItem(items, key, step) {
	const from = items.findIndex(item => item.key === key);
	let to = from + step;
	while (items[to] && (items[to].removed || isImage(items[to]) !== isImage(items[from]))) to += step;
	if (!items[to]) return items;
	const moved = [...items];
	[moved[from], moved[to]] = [moved[to], moved[from]];
	return moved;
}

export function mergeLoaded(items, loaded) {
	const existing = items.filter(item => !isNew(item));
	const merged = showcaseItems(loaded).map(item => {
		const { removed, content } = existing.find(({ key }) => key === item.key) ?? {};
		return { ...item, ...(removed && { removed }), ...(content && { content }) };
	});
	const isSameList = existing.length === merged.length && existing.every(({ key, index }) => merged[index]?.key === key);
	return isSameList
		? items.map(item => isNew(item) ? item : merged[item.index])
		: [...merged, ...items.filter(isNew)];
}

export function videoId(link) {
	const text = link.trim();
	if (VIDEO_ID.test(text)) return text;
	let url;
	try {
		url = new URL(/^https?:\/\//i.test(text) ? text : `https://${text}`);
	} catch {
		return null;
	}
	const [first, second] = url.pathname.split('/').filter(Boolean);
	let id = null;
	if (url.hostname === 'youtu.be') id = first;
	else if (YOUTUBE_HOSTS.includes(url.hostname)) id = ['shorts', 'live', 'embed'].includes(first) ? second : url.searchParams.get('v');
	return VIDEO_ID.test(id ?? '') ? id : null;
}
