import test from 'node:test';
import assert from 'node:assert/strict';
import { addText } from './addon-text.js';

test('text fills an empty box', () => {
	assert.equal(addText('', 'New'), 'New');
	assert.equal(addText(' \n', 'New'), 'New');
});

test('text goes below what is already written', () => {
	assert.equal(addText('Mine\n', 'New'), 'Mine\n\nNew');
});

test('adding nothing changes nothing', () => {
	assert.equal(addText('Mine\n', ''), 'Mine\n');
});
