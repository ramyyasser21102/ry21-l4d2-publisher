import assert from 'node:assert/strict';
import test from 'node:test';
import { destinationFolder, extractDestination } from './extract-destination.js';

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

test('a saved destination is shown as a folder', () => {
	const folders = { temp_dir: 'C:\\temp', game_dir: 'C:\\game', downloads_dir: 'C:\\downloads', game: { addons_folder: 'garrysmod/addons' } };
	assert.equal(destinationFolder({ NamedDirectory: 'C:\\mods' }, folders, '\\'), 'C:\\mods');
	assert.equal(destinationFolder({ Directory: 'C:\\mods' }, folders, '\\'), 'C:\\mods');
	assert.equal(destinationFolder('Temp', folders, '\\'), 'C:\\temp');
	assert.equal(destinationFolder('Downloads', folders, '\\'), 'C:\\downloads');
	assert.equal(destinationFolder('Addons', folders, '\\'), 'C:\\game\\garrysmod\\addons');
	assert.equal(destinationFolder('Addons', { ...folders, game_dir: null }, '\\'), '');
});
