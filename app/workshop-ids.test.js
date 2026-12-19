import assert from 'node:assert/strict';
import test from 'node:test';
import { workshopIds } from './workshop-ids.js';

test('finds ids and links', () => {
	assert.deepEqual(workshopIds('123, 456'), [123, 456]);
	assert.deepEqual(workshopIds('https://steamcommunity.com/sharedfiles/filedetails/?id=789'), [789]);
	assert.deepEqual(workshopIds('https://steamcommunity.com/workshop/filedetails/?id=789&searchtext=gun'), [789]);
});

test('each id is returned once', () => {
	assert.deepEqual(workshopIds('123\n123 https://steamcommunity.com/sharedfiles/filedetails/?id=123'), [123]);
});

test('text without a Workshop id gives nothing', () => {
	for (const text of ['', 'hello', 'https://example.com/?id=5', '0']) assert.deepEqual(workshopIds(text), [], text);
});
