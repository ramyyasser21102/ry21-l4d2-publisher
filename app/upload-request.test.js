import test from 'node:test';
import assert from 'node:assert/strict';
import { isComplete, uploadRequest } from './upload-request.js';

const published = { id: 5, title: 'Mod', description: 'Text', visibility: 'public', tags: ['Scripts', 'Weapons'] };
const unchanged = { ...published, path: '', preview: null, upscale: false, changes: '' };

test('a new item sends every field', () => {
	const form = { ...unchanged, title: ' Mod ', path: 'C:/addon', preview: 'icon.png', upscale: true };
	assert.deepEqual(uploadRequest(form, null), {
		path: 'C:/addon', preview: 'icon.png', upscale: true,
		title: 'Mod', description: 'Text', visibility: 'public', tags: ['Scripts', 'Weapons'],
	});
});

test('an untouched update has nothing to send', () => {
	const request = uploadRequest(unchanged, published);
	assert.deepEqual(request, { id: 5 });
	assert.equal(isComplete(request), false);
});

test('an update sends only the changed fields', () => {
	const request = uploadRequest({ ...unchanged, description: 'New text', changes: 'Fixes' }, published);
	assert.deepEqual(request, { id: 5, description: 'New text', changes: 'Fixes' });
	assert.equal(isComplete(request), true);
});

test('tag order does not count as a change', () => {
	assert.deepEqual(uploadRequest({ ...unchanged, tags: ['Weapons', 'Scripts'] }, published), { id: 5 });
	assert.deepEqual(uploadRequest({ ...unchanged, tags: ['Weapons'] }, published), { id: 5, tags: ['Weapons'] });
});

test('line endings do not count as a change', () => {
	const windows = { ...published, description: 'One\r\nTwo' };
	assert.deepEqual(uploadRequest({ ...unchanged, description: 'One\nTwo' }, windows), { id: 5 });
});

test('required fields cannot be empty', () => {
	const complete = uploadRequest({ ...unchanged, path: 'C:/addon' }, null);
	assert.equal(isComplete(complete), true);
	for (const field of ['path', 'title', 'description']) assert.equal(isComplete({ ...complete, [field]: '' }), false, field);
	assert.equal(isComplete({ ...complete, tags: [] }), false);
	assert.equal(isComplete({ id: 5, title: '' }), false);
	assert.equal(isComplete({ id: 5, tags: [] }), false);
	assert.equal(isComplete({ id: 5, changes: 'note only' }), false);
});
