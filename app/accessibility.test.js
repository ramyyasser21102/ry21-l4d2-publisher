import assert from 'node:assert/strict';
import test from 'node:test';
import { accessibilityClasses } from './accessibility.js';

test('nothing changes by default', () => {
	assert.deepEqual(accessibilityClasses({ color_blind: false, reduce_motion: false }, false), { 'color-blind': false, 'reduce-motion': false });
});

test('color-blind mode follows its setting', () => {
	assert.equal(accessibilityClasses({ color_blind: true, reduce_motion: false }, false)['color-blind'], true);
});

test('motion is reduced by the setting or by Windows', () => {
	assert.equal(accessibilityClasses({ reduce_motion: true }, false)['reduce-motion'], true);
	assert.equal(accessibilityClasses({ reduce_motion: false }, true)['reduce-motion'], true);
});
