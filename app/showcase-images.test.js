import test from 'node:test';
import assert from 'node:assert/strict';
import { changeCounts, imagesRequest, mergeLoaded, moveItem, newItem, showcaseItems, videoId } from './showcase-images.js';

const listOf = (urls, kind = 'image') => urls.map((url, index) => ({ index, url, name: url, kind }));
const loaded = listOf(['a', 'b', 'c']);
const marked = (items, position, mark) => items.map((item, index) => index === position ? { ...item, ...mark } : item);
const picture = { path: 'new.png', name: 'new.png', preview: 'data:' };
const kept = (...indexes) => indexes.map(index => ({ index }));

test('no changes send nothing', () => {
	assert.equal(imagesRequest(loaded, showcaseItems(loaded)), undefined);
	assert.equal(imagesRequest([], []), undefined);
	assert.equal(imagesRequest(null, []), undefined);
});

test('the whole wanted list is sent with the list it is based on', () => {
	const items = [...marked(marked(showcaseItems(loaded), 1, { content: picture }), 2, { removed: true }), newItem('video', { video: 'jHgZh4GV9G0' })];
	assert.deepEqual(imagesRequest(loaded, items), {
		expected: ['a', 'b', 'c'],
		items: [{ index: 0 }, { index: 1, path: 'new.png' }, { video: 'jHgZh4GV9G0' }],
	});
	assert.deepEqual(changeCounts(items), { added: 1, replaced: 1, removed: 1, moved: false });
});

test('items can be added before the list is known', () => {
	assert.deepEqual(imagesRequest(null, [newItem('image', picture)]), { expected: null, items: [{ path: 'new.png' }] });
});

const mixed = [{ index: 0, url: 'a', name: '', kind: 'image' }, { index: 1, url: 'v', name: '', kind: 'video' }, { index: 2, url: 'b', name: '', kind: 'image' }];

test('items move only among items of their own kind', () => {
	const items = showcaseItems(mixed);
	const [image, video] = items;
	assert.equal(moveItem(items, video.key, 1), items);
	assert.equal(moveItem(items, video.key, -1), items);
	const moved = moveItem(items, image.key, 1);
	assert.deepEqual(imagesRequest(mixed, moved).items, kept(2, 1, 0));
	assert.deepEqual(changeCounts(moved), { added: 0, replaced: 0, removed: 0, moved: true });
});

test('moving back leaves nothing to send, whatever happened to the other kind', () => {
	const items = showcaseItems(mixed);
	const added = newItem('video', { video: 'jHgZh4GV9G0' });
	const withVideoFirst = moveItem([...items, added], added.key, -1);
	const withoutIt = withVideoFirst.filter(({ key }) => key !== added.key);
	assert.equal(imagesRequest(mixed, withoutIt), undefined);
	assert.equal(changeCounts(withoutIt).moved, false);
});

test('items that keep their place are sent at their place', () => {
	const added = newItem('image', picture);
	const items = moveItem([...showcaseItems(mixed), added], added.key, -1);
	assert.deepEqual(imagesRequest(mixed, items).items, [{ index: 0 }, { index: 1 }, { path: 'new.png' }, { index: 2 }]);
});

test('moving skips removed items and stops at the ends', () => {
	const items = marked(showcaseItems(loaded), 1, { removed: true });
	assert.deepEqual(imagesRequest(loaded, moveItem(items, items[0].key, 1)).items, kept(2, 0));
	assert.equal(moveItem(items, items[0].key, -1), items);
	assert.equal(moveItem(items, items[2].key, 1), items);
});

test('a new item before an existing one counts as a new order', () => {
	const added = newItem('image', picture);
	const items = moveItem([...showcaseItems(loaded), added], added.key, -1);
	assert.deepEqual(imagesRequest(loaded, items).items, [{ index: 0 }, { index: 1 }, { path: 'new.png' }, { index: 2 }]);
	assert.deepEqual(changeCounts(items), { added: 1, replaced: 0, removed: 0, moved: true });
});

test('copies of the same image are changed one by one', () => {
	const copies = listOf(['a', 'a', 'a']);
	const items = showcaseItems(copies);
	assert.equal(new Set(items.map(({ key }) => key)).size, 3);
	assert.deepEqual(imagesRequest(copies, marked(items, 1, { removed: true })).items, kept(0, 2));
});

test('changes and order survive loading the same list again', () => {
	const added = newItem('image', picture);
	const items = moveItem([...marked(showcaseItems(loaded), 0, { content: picture }), added], added.key, -1);
	assert.deepEqual(mergeLoaded(items, loaded), items);
});

test('when the list changed, marks stay with their image and new items go to the end', () => {
	const added = newItem('image', picture);
	const items = [added, ...marked(marked(showcaseItems(loaded), 1, { removed: true }), 2, { content: picture })];
	const reloaded = listOf(['c', 'b', 'd']);
	assert.deepEqual(imagesRequest(reloaded, mergeLoaded(items, reloaded)).items, [{ index: 0, path: 'new.png' }, { index: 2 }, { path: 'new.png' }]);
	assert.deepEqual(mergeLoaded(marked(showcaseItems(loaded), 1, { removed: true }), listOf(['a'])).map(({ removed }) => removed), [undefined]);
});

test('video links give the video id', () => {
	const id = 'jHgZh4GV9G0';
	for (const link of [
		id,
		`https://www.youtube.com/watch?v=${id}`,
		`https://www.youtube.com/watch?list=PL1&v=${id}&t=5s`,
		`youtube.com/watch?v=${id}`,
		`https://m.youtube.com/watch?v=${id}`,
		` https://youtu.be/${id}?si=abc `,
		`https://www.youtube.com/shorts/${id}`,
		`https://www.youtube.com/live/${id}?feature=share`,
		`https://www.youtube.com/embed/${id}`,
	]) assert.equal(videoId(link), id, link);
	for (const link of ['', 'hello', 'https://vimeo.com/12345678901', `https://example.com/watch?v=${id}`, `https://youtube.com.example.com/watch?v=${id}`, 'https://www.youtube.com/watch?v=short', 'https://www.youtube.com/@channel', 'https://'])
		assert.equal(videoId(link), null, link);
});
