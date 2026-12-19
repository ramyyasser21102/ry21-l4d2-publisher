import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';
import { formattingLocale, textDirection } from './locale.js';

const readStrings = language => JSON.parse(fs.readFileSync(new URL(`../i18n/${language}.json`, import.meta.url)));
const flatten = (strings, prefix = '') => Object.entries(strings).flatMap(([key, value]) =>
	typeof value === 'object' ? flatten(value, `${prefix}${key}/`) : [[prefix + key, value]]
);
const placeholders = text => [...new Set([...text.matchAll(/\{(\w+)/g)].map(match => match[1]))].sort();

test('only Arabic reads right to left', () => {
	assert.equal(textDirection('ar'), 'rtl');
	assert.equal(textDirection('ar-EG'), 'rtl');
	assert.equal(textDirection('en'), 'ltr');
	assert.equal(textDirection('zh-cn'), 'ltr');
	assert.equal(textDirection(null), 'ltr');
});

test('Arabic dates and numbers keep Western digits', () => {
	const locale = formattingLocale('ar-EG');
	assert.equal(new Intl.NumberFormat(locale).format(123), '123');
	assert.match(new Intl.RelativeTimeFormat(locale).format(-5, 'month'), /5/);
	assert.match(new Intl.RelativeTimeFormat(locale).format(-5, 'month'), /\p{Script=Arabic}/u);
});

test('the Korean file name maps to the real language code', () => {
	assert.equal(formattingLocale('kr'), 'ko');
	assert.equal(formattingLocale('pt-BR'), 'pt-BR');
});

test('Arabic has every English string with the same placeholders', () => {
	const english = flatten(readStrings('en'));
	const arabic = new Map(flatten(readStrings('ar')));
	assert.deepEqual([...arabic.keys()].sort(), english.map(([key]) => key).sort());
	for (const [key, text] of english) {
		assert.deepEqual(placeholders(arabic.get(key)), placeholders(text), key);
	}
});
