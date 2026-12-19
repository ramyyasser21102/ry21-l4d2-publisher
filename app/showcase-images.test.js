import test from 'node:test';
import assert from 'node:assert/strict';
import { imagesRequest, NO_IMAGE_CHANGES, withKeys, withoutMissing } from './showcase-images.js';

const listOf = urls => withKeys(urls.map((url, index) => ({ index, url })));
const images = listOf(['a', 'b', 'c']);
const changes = { added: [{ path: 'new.png' }], replaced: { [images[1].key]: { path: 'other.jpg' } }, removed: [images[2].key] };

test('no changes send nothing', () => {
	assert.equal(imagesRequest(images, NO_IMAGE_CHANGES), undefined);
	assert.equal(imagesRequest(null, NO_IMAGE_CHANGES), undefined);
});

test('every change names the image it is about', () => {
	assert.deepEqual(imagesRequest(images, changes), {
		add: ['new.png'],
		replace: [{ index: 1, url: 'b', path: 'other.jpg' }],
		remove: [{ index: 2, url: 'c' }],
	});
});

test('images can be added before the list is known', () => {
	assert.deepEqual(imagesRequest(null, { ...NO_IMAGE_CHANGES, added: changes.added }), { add: ['new.png'], replace: [], remove: [] });
});

test('changes to images that are gone are dropped', () => {
	assert.deepEqual(withoutMissing(changes, listOf(['c'])), { added: changes.added, replaced: {}, removed: changes.removed });
	assert.deepEqual(withoutMissing(changes, images), changes);
});

test('copies of the same image are changed one by one', () => {
	const copies = listOf(['a', 'a', 'a']);
	const request = imagesRequest(copies, { added: [], replaced: { [copies[0].key]: { path: 'other.jpg' } }, removed: [copies[2].key] });
	assert.deepEqual(request.replace, [{ index: 0, url: 'a', path: 'other.jpg' }]);
	assert.deepEqual(request.remove, [{ index: 2, url: 'a' }]);
});

test('a marked copy stays marked when the list is loaded again', () => {
	const removed = [listOf(['b', 'a', 'a'])[2].key];
	const reloaded = listOf(['a', 'a']);
	assert.deepEqual(imagesRequest(reloaded, withoutMissing({ ...NO_IMAGE_CHANGES, removed }, reloaded)).remove, [{ index: 1, url: 'a' }]);
	assert.deepEqual(withoutMissing({ ...NO_IMAGE_CHANGES, removed }, listOf(['a'])).removed, []);
});
