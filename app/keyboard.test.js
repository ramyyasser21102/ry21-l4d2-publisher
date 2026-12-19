import assert from 'node:assert/strict';
import test from 'node:test';
import { neighbourIndex } from './keyboard.js';

test('arrow keys move one item at a time', () => {
	assert.equal(neighbourIndex(0, 'ArrowDown', 3), 1);
	assert.equal(neighbourIndex(2, 'ArrowUp', 3), 1);
});

test('movement wraps around at both ends', () => {
	assert.equal(neighbourIndex(2, 'ArrowDown', 3), 0);
	assert.equal(neighbourIndex(0, 'ArrowUp', 3), 2);
});

test('with nothing selected, down starts at the first item and up at the last', () => {
	assert.equal(neighbourIndex(-1, 'ArrowDown', 3), 0);
	assert.equal(neighbourIndex(-1, 'ArrowUp', 3), 2);
});
