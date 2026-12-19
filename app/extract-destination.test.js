import assert from 'node:assert/strict';
import test from 'node:test';
import { extractDestination } from './extract-destination.js';

test('a picked folder gets a subfolder when the box is checked', () => {
	assert.deepEqual(extractDestination('browse', 'C:\\mods', true), { NamedDirectory: 'C:\\mods' });
});

test('a picked folder is used directly when the box is unchecked', () => {
	assert.deepEqual(extractDestination('browse', 'C:\\mods', false), { Directory: 'C:\\mods' });
});

test('known folders do not depend on the box', () => {
	for (const createFolder of [true, false]) {
		assert.equal(extractDestination('tmp', 'C:\\temp', createFolder), 'Temp');
		assert.equal(extractDestination('addons', 'C:\\addons', createFolder), 'Addons');
		assert.equal(extractDestination('downloads', 'C:\\downloads', createFolder), 'Downloads');
	}
});
