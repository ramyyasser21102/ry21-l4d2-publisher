import test from 'node:test';
import assert from 'node:assert/strict';
import { editedFields, isComplete, missingFields, publishedAfter, uploadRequest } from './upload-request.js';

const tagGroups = [{ name: 'content', tags: ['Scripts', 'Weapons'], required: false, limit: null }];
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
	assert.equal(isComplete(request, tagGroups), false);
});

test('an update sends only the changed fields', () => {
	const request = uploadRequest({ ...unchanged, description: 'New text', changes: 'Fixes' }, published);
	assert.deepEqual(request, { id: 5, description: 'New text', changes: 'Fixes' });
	assert.equal(isComplete(request, tagGroups), true);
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
	assert.equal(isComplete(complete, tagGroups), true);
	for (const field of ['path', 'title', 'description']) assert.equal(isComplete({ ...complete, [field]: '' }, tagGroups), false, field);
	assert.equal(isComplete({ ...complete, tags: [] }, tagGroups), false);
	assert.equal(isComplete({ id: 5, title: '' }, tagGroups), false);
	assert.equal(isComplete({ id: 5, tags: [] }, tagGroups), false);
	assert.equal(isComplete({ id: 5, changes: 'note only' }, tagGroups), false);
});

test('missing fields are named', () => {
	const empty = uploadRequest({ ...unchanged, title: ' ', description: '', tags: [] }, null);
	assert.deepEqual(missingFields(empty, tagGroups), ['path', 'title', 'description', 'tags']);
	assert.deepEqual(missingFields({ id: 5, title: '' }, tagGroups), ['title']);
	assert.deepEqual(missingFields({ id: 5 }, tagGroups), []);
});

test('only fields that differ from the start count as edited', () => {
	const start = { title: 'Mod', description: 'One\r\nTwo', tags: ['Scripts', 'Weapons'], path: 'C:/addon', preview: null, changes: '' };
	assert.deepEqual(editedFields({ ...start, description: 'One\nTwo', tags: ['Weapons', 'Scripts'], upscale: true }, start), []);
	assert.deepEqual(editedFields({ ...start, title: 'New', preview: 'icon.png', changes: 'Fixes' }, start), ['title', 'preview', 'changes']);
});

test('after an update the sent values become the published ones', () => {
	const request = { id: 5, title: 'New', tags: ['UI'], path: 'C:/addon', preview: 'icon.png', changes: 'Fixes' };
	assert.deepEqual(publishedAfter(published, request), { ...published, title: 'New', tags: ['UI'] });
});

test('images alone are an update', () => {
	const images = { expected: [], items: [{ path: 'new.png' }] };
	const request = uploadRequest({ ...unchanged, images }, published);
	assert.deepEqual(request, { id: 5, images });
	assert.equal(isComplete(request, tagGroups), true);
});
