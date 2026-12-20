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
		assert.equal(extractDestination('extracted', 'C:\\extracted', createFolder), 'Extracted');
		assert.equal(extractDestination('addons', 'C:\\addons', createFolder), 'Addons');
	}
});

test('a saved destination is shown as a folder', () => {
	const folders = { extracted_dir: 'C:\\Main\\Garry\'s Mod\\Extracted', game_dir: 'C:\\game', game: { addons_folder: 'garrysmod/addons' } };
	assert.equal(destinationFolder({ NamedDirectory: 'C:\\mods' }, folders, '\\'), 'C:\\mods');
	assert.equal(destinationFolder({ Directory: 'C:\\mods' }, folders, '\\'), 'C:\\mods');
	assert.equal(destinationFolder('Extracted', folders, '\\'), 'C:\\Main\\Garry\'s Mod\\Extracted');
	assert.equal(destinationFolder('Extracted', { ...folders, extracted_dir: null }, '\\'), '');
	assert.equal(destinationFolder('Addons', folders, '\\'), 'C:\\game\\garrysmod\\addons');
	assert.equal(destinationFolder('Addons', { ...folders, game_dir: null }, '\\'), '');
});
