import test from 'node:test';
import assert from 'node:assert/strict';
import { imagesRequest, NO_IMAGE_CHANGES, withoutMissing } from './showcase-images.js';

const images = [{ index: 0, url: 'a' }, { index: 1, url: 'b' }, { index: 2, url: 'c' }];
const changes = { added: [{ path: 'new.png' }], replaced: { b: { path: 'other.jpg' } }, removed: ['c'] };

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
	assert.deepEqual(withoutMissing(changes, [{ index: 0, url: 'c' }]), { added: changes.added, replaced: {}, removed: ['c'] });
	assert.deepEqual(withoutMissing(changes, images), changes);
});
