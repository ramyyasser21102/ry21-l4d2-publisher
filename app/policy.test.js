import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';
import { needsAcknowledgement, policyBlocks, POLICY_VERSION } from './policy.js';

const read = file => fs.readFileSync(new URL(`../${file}`, import.meta.url), 'utf8');

test('the policy is shown until its current version is accepted', () => {
	assert.equal(needsAcknowledgement({ accepted_policy_version: null }), true);
	assert.equal(needsAcknowledgement({}), true);
	assert.equal(needsAcknowledgement({ accepted_policy_version: POLICY_VERSION - 1 }), true);
	assert.equal(needsAcknowledgement({ accepted_policy_version: POLICY_VERSION }), false);
});

test('a policy is split into headings, paragraphs and lists', () => {
	const expected = [
		{ heading: 'Use' },
		{ text: 'Do not:' },
		{ items: ['One.', 'Two - three.'] },
	];
	const markdown = '# Title\n\n## Use\n\nDo not:\n\n- One.\n- Two - three.\n';
	assert.deepEqual(policyBlocks(markdown), expected);
	assert.deepEqual(policyBlocks(markdown.replaceAll('\n', '\r\n')), expected);
});

test('the Arabic policy has the same structure as the English one', () => {
	const structure = file => policyBlocks(read(file)).map(block => [Object.keys(block)[0], block.items?.length]);
	const english = structure('ACCEPTABLE_USE_POLICY.md');
	assert.equal(english.filter(([kind]) => kind === 'heading').length, 6);
	assert.deepEqual(structure('ACCEPTABLE_USE_POLICY.ar.md'), english);
});

test('the README links to the policy', () => {
	const [, file] = read('README.md').match(/\[Acceptable Use Policy\]\(\.\/(.+?)\)/);
	assert.match(read(file), /^# Acceptable Use Policy/);
});
