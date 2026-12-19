import assert from 'node:assert/strict';
import test from 'node:test';
import { addWaiting, inDisplayOrder, isRunning } from './downloader-list.js';

const started = (ws_id, transaction) => ({ ws_id, transaction: { progress: 0, finished: false, ...transaction } });
const ids = jobs => jobs.map(job => job.ws_id);

test('added addons wait until they are started', () => {
	const [job] = addWaiting([], [{ ws_id: 1, size: 10 }], 'ws_id');
	assert.equal(job.waiting, true);
	assert.equal(job.size, 10);
	assert.equal(isRunning(job), false);
});

test('an addon that is waiting or running is not added again', () => {
	const jobs = addWaiting([started(1), started(2, { progress: 50 })], [{ ws_id: 3 }], 'ws_id');
	assert.deepEqual(ids(addWaiting(jobs, [{ ws_id: 1 }, { ws_id: 2 }, { ws_id: 3 }, { ws_id: 4 }], 'ws_id')), [1, 2, 3, 4]);
});

test('a failed or finished addon can be added again', () => {
	const jobs = [started(1, { error: ['ERR_STEAM_ERROR'] }), started(2, { finished: true, progress: 100 })];
	assert.deepEqual(ids(addWaiting(jobs, [{ ws_id: 1 }, { ws_id: 2 }], 'ws_id')), [1, 2, 1, 2]);
});

test('only started jobs that have not ended are running', () => {
	assert.equal(isRunning(started(1)), true);
	assert.equal(isRunning(started(1, { progress: 50 })), true);
	assert.equal(isRunning(started(1, { finished: true })), false);
	assert.equal(isRunning(started(1, { error: ['ERR_STEAM_ERROR'] })), false);
});

test('jobs are listed as in progress, queued, waiting, then ended', () => {
	const jobs = addWaiting([
		started(1, { error: ['ERR_STEAM_ERROR'], progress: 20 }),
		started(2, { finished: true, progress: 100 }),
		started(3),
		started(4, { progress: 50 }),
	], [{ ws_id: 5 }, { ws_id: 6 }], 'ws_id');
	assert.deepEqual(ids(inDisplayOrder(jobs)), [4, 3, 5, 6, 1, 2]);
	assert.deepEqual(ids(jobs), [1, 2, 3, 4, 5, 6]);
});
