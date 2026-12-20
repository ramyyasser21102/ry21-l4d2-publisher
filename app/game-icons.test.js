import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';

test('every game has an icon for the game picker', () => {
	const games = [...fs.readFileSync(new URL('../src-tauri/src/game.rs', import.meta.url), 'utf8').matchAll(/^\tid: "(\w+)"/gm)].map(match => match[1]);
	assert.ok(games.length >= 2);
	for (const game of games) assert.ok(fs.existsSync(new URL(`../public/img/${game}/icon.jpg`, import.meta.url)), game);
});
