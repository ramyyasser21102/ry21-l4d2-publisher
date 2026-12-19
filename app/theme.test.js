import assert from 'node:assert/strict';
import test from 'node:test';
import { readableTextOn, themeColor } from './theme.js';

test('a color saved by the old theme becomes the new default', () => {
	assert.equal(themeColor('neutral', 0x006dc7), 0xa6b65c);
	assert.equal(themeColor('success', 0x30a661), 0x829c59);
	assert.equal(themeColor('error', 0xa80000), 0xa63830);
});

test('a color the user picked is kept', () => {
	assert.equal(themeColor('neutral', 0x123456), 0x123456);
	assert.equal(themeColor('success', 0x006dc7), 0x006dc7);
	assert.equal(themeColor('error', 0), 0);
});

test('text stays readable on any custom color', () => {
	assert.equal(readableTextOn(0xa6b65c), 'var(--text-on-light)');
	assert.equal(readableTextOn(0xffffff), 'var(--text-on-light)');
	assert.equal(readableTextOn(0xa63830), 'var(--text-on-dark)');
	assert.equal(readableTextOn(0x000080), 'var(--text-on-dark)');
});
