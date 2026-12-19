import assert from 'node:assert/strict';
import test from 'node:test';
import { cachedPage } from './page-cache.js';

test('a loaded page is requested once', async () => {
	const cache = [];
	let requests = 0;
	const load = async () => { requests++; return [1, ['addon']]; };
	assert.deepEqual(await cachedPage(cache, 1, load), [1, ['addon']]);
	assert.deepEqual(await cachedPage(cache, 1, load), [1, ['addon']]);
	assert.equal(requests, 1);
});

test('an empty answer is an error, and the next try can work', async () => {
	const cache = [];
	await assert.rejects(cachedPage(cache, 1, async () => null), error => error === 'ERR_PAGE_FAILED');
	assert.deepEqual(await cachedPage(cache, 1, async () => [0, []]), [0, []]);
});

test('a failed request is not remembered', async () => {
	const cache = [];
	await assert.rejects(cachedPage(cache, 1, async () => { throw 'lost'; }), error => error === 'lost');
	assert.deepEqual(await cachedPage(cache, 1, async () => [0, []]), [0, []]);
});

test('a late failure does not remove a newer request', async () => {
	const cache = [];
	let fail;
	const old = cachedPage(cache, 1, () => new Promise((_, reject) => { fail = reject; }));
	cache.length = 0;
	const newer = cachedPage(cache, 1, async () => [0, []]);
	fail('lost');
	await assert.rejects(old);
	assert.equal(cachedPage(cache, 1, async () => null), newer);
});
