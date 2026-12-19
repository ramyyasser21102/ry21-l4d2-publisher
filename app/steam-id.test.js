import test from 'node:test';
import assert from 'node:assert/strict';
import { steam2Id } from './steam-id.js';

test('writes an account id the way Steam2 does', () => {
	assert.equal(steam2Id('76561197960287930'), 'STEAM_1:0:11101');
	assert.equal(steam2Id('76561197960265729'), 'STEAM_1:1:0');
});
