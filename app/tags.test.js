import test from 'node:test';
import assert from 'node:assert/strict';
import { hasNeededTags, knownTags, toggleTag } from './tags.js';

const FREE = [{ name: 'content', tags: ['Scripts', 'Weapons', 'Sounds'], required: false, limit: null }];
const LIMITED = [
	{ name: 'type', tags: ['ServerContent', 'map', 'tool'], required: true, limit: 1 },
	{ name: 'tags', tags: ['fun', 'build', 'water'], required: false, limit: 2 },
];

test('a tag is added and removed', () => {
	assert.deepEqual(toggleTag(['Scripts'], FREE[0], 'Sounds'), ['Scripts', 'Sounds']);
	assert.deepEqual(toggleTag(['Scripts', 'Sounds'], FREE[0], 'Scripts'), ['Sounds']);
});

test('choosing in a group for one tag replaces the earlier choice', () => {
	assert.deepEqual(toggleTag(['map', 'fun'], LIMITED[0], 'tool'), ['fun', 'tool']);
	assert.deepEqual(toggleTag(['tool'], LIMITED[0], 'tool'), ['tool']);
});

test('a full group takes no more tags', () => {
	assert.deepEqual(toggleTag(['tool', 'fun', 'build'], LIMITED[1], 'water'), ['tool', 'fun', 'build']);
	assert.deepEqual(toggleTag(['tool', 'fun', 'build'], LIMITED[1], 'fun'), ['tool', 'build']);
});

test('tags from Steam are matched without regard to case', () => {
	assert.deepEqual(knownTags(['Addon', 'Tool', 'Fun', 'servercontent'], LIMITED), ['tool', 'fun', 'ServerContent']);
});

test('needed tags depend on the game', () => {
	assert.equal(hasNeededTags([], FREE), false);
	assert.equal(hasNeededTags(['Scripts'], FREE), true);
	assert.equal(hasNeededTags(['fun'], LIMITED), false);
	assert.equal(hasNeededTags(['tool'], LIMITED), true);
});
