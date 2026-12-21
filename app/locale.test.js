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

test('every language explains the empty downloader', () => {
	const languages = fs.readdirSync(new URL('../i18n/', import.meta.url)).filter(file => file.endsWith('.json')).map(file => file.replace('.json', ''));
	const keys = ['downloading_empty', 'downloading_empty_hint', 'extracting_empty', 'extracting_empty_hint'];
	const english = readStrings('en');
	for (const language of languages) {
		const strings = readStrings(language);
		for (const key of keys) {
			assert.ok(strings[key], `${language} is missing ${key}`);
			if (language !== 'en') assert.notEqual(strings[key], english[key], `${language} has ${key} in English`);
		}
		for (const unused of ['waiting', 'extraction_tip', 'downloading_tip']) assert.ok(!(unused in strings), `${language} still has ${unused}`);
	}
});

test('every language explains the waiting downloads and extractions', () => {
	const english = readStrings('en');
	for (const file of fs.readdirSync(new URL('../i18n/', import.meta.url))) {
		const language = file.replace('.json', '');
		const strings = readStrings(language);
		for (const key of ['download', 'extract', 'waiting_to_start', 'download_all', 'extract_all', 'remove_running_warning']) {
			assert.ok(strings[key], `${language} is missing ${key}`);
		}
		if (language !== 'en') assert.notEqual(strings.remove_running_warning, english.remove_running_warning, language);
	}
});

test('every language has all of the settings text', () => {
	const settingsKeys = language => flatten(readStrings(language).settings).map(([key]) => key).sort();
	for (const language of ['ar', 'de', 'es', 'fr', 'kr', 'nl', 'pl', 'pt-BR', 'ru', 'tr', 'uk', 'zh-cn']) {
		assert.deepEqual(settingsKeys(language), settingsKeys('en'), language);
		assert.ok(readStrings(language).based_on, `${language} is missing based_on`);
	}
});

test('every language has all of the addon page text', () => {
	const languages = fs.readdirSync(new URL('../i18n/', import.meta.url)).map(file => file.replace('.json', ''));
	const groups = ['editor', 'fields', 'visibility', 'tag_groups'];
	const texts = ['publish_new', 'publish_exclamation', 'update_exclamation', 'publish_icon', 'workshop_page', 'browse', 'browse_folder', 'browse_vpk', 'remove_icon', 'icon_instructions', 'upscale_addon_icon', 'ignored_file_patterns', 'ignored_for_convenience', 'add_ellipsis', 'file_browser', 'file_browser_select', 'no_files_found', 'PUBLISH_UPLOADING_IMAGES', 'ERR_IMAGES_CHANGED'];
	const english = readStrings('en');
	for (const language of languages) {
		const strings = readStrings(language);
		for (const group of groups) {
			const translated = new Map(flatten(strings[group] ?? {}));
			for (const [key, text] of flatten(english[group])) {
				assert.ok(translated.get(key), `${language} is missing ${group}/${key}`);
				assert.deepEqual(placeholders(translated.get(key)), placeholders(text), `${language} ${group}/${key}`);
			}
		}
		for (const key of texts) assert.ok(strings[key], `${language} is missing ${key}`);
		for (const unused of ['update_warning', 'addon_title', 'addon_path', 'addon_description', 'changelog']) assert.ok(!(unused in strings), `${language} still has ${unused}`);
	}
});

test('no language names one game in its texts', () => {
	for (const file of fs.readdirSync(new URL('../i18n/', import.meta.url))) {
		const named = flatten(readStrings(file.replace('.json', ''))).filter(([, text]) => /left ?4 ?dead/i.test(text));
		assert.deepEqual(named, [], file);
	}
});

test('texts name a file format only when the error belongs to it', () => {
	const vpkOnly = ['ERR_VPK_MULTI_PART', 'ERR_VPK_UNSUPPORTED_NAME', 'ERR_VPK_TOO_LARGE'];
	const english = new Map(flatten(readStrings('en')));
	for (const file of fs.readdirSync(new URL('../i18n/', import.meta.url))) {
		const texts = flatten(readStrings(file.replace('.json', '')));
		assert.deepEqual(texts.filter(([key, text]) => !vpkOnly.includes(key) && /vpk|gma/i.test(text)), [], file);
		for (const [key, text] of texts.filter(([key]) => english.get(key)?.includes('{format}'))) {
			assert.ok(text.includes('{format}'), `${file} ${key}`);
		}
	}
});

test('every language explains the game picker', () => {
	const english = readStrings('en');
	for (const file of fs.readdirSync(new URL('../i18n/', import.meta.url))) {
		const strings = readStrings(file.replace('.json', ''));
		assert.ok(strings.game, `${file} is missing game`);
		assert.ok(strings.choose_game_busy, `${file} is missing choose_game_busy`);
		if (file !== 'en.json') assert.notEqual(strings.choose_game_busy, english.choose_game_busy, file);
	}
});


test('every language greets the players of every game', () => {
	const games = [...fs.readFileSync(new URL('../src-tauri/src/game.rs', import.meta.url), 'utf8').matchAll(/^\tid: "(\w+)"/gm)].map(match => match[1]);
	assert.ok(games.length >= 2);
	for (const file of fs.readdirSync(new URL('../i18n/', import.meta.url))) {
		const { titles, greetings } = readStrings(file.replace('.json', ''));
		for (const game of games) assert.ok(titles?.[game], `${file} is missing titles/${game}`);
		for (const time of ['morning', 'afternoon', 'evening']) {
			assert.deepEqual(placeholders(greetings[time]), ['name', 'title'], `${file} ${time}`);
			assert.deepEqual(placeholders(greetings[`${time}.anon`]), ['title'], `${file} ${time}.anon`);
		}
	}
});

test('every language credits the author and links to the project', () => {
	for (const file of fs.readdirSync(new URL('../i18n/', import.meta.url))) {
		const strings = readStrings(file.replace('.json', ''));
		assert.match(strings.created_by ?? '', /\{name\}/, file);
		for (const key of ['star_project', 'report_problem']) assert.ok(strings[key], `${file} is missing ${key}`);
	}
});


test('every language has the About dialog texts', () => {
	const keys = ['about_credits', 'star_on_github', 'description', 'development', 'developer', 'acknowledgements', 'original_creator', 'star_project', 'report_issue', 'not_affiliated', 'close'];
	const english = readStrings('en').credits ?? {};
	for (const file of fs.readdirSync(new URL('../i18n/', import.meta.url))) {
		const language = file.replace('.json', '');
		const credits = readStrings(language).credits ?? {};
		for (const key of keys) {
			assert.ok(credits[key], `${language} is missing credits.${key}`);
			if (language !== 'en') assert.notEqual(credits[key], english[key], `${language} has credits.${key} in English`);
		}
	}
});

test('every language has the policy texts and one link in the publishing notice', () => {
	const english = readStrings('en').policy ?? {};
	for (const file of fs.readdirSync(new URL('../i18n/', import.meta.url))) {
		const language = file.replace('.json', '');
		const policy = readStrings(language).policy ?? {};
		for (const key of ['title', 'purpose', 'prohibited', 'acknowledge', 'accept', 'decline', 'notice']) {
			assert.ok(policy[key], `${language} is missing policy.${key}`);
			if (language !== 'en') assert.notEqual(policy[key], english[key], `${language} has policy.${key} in English`);
		}
		const parts = policy.notice.split('|');
		assert.equal(parts.length, 3, language);
		assert.ok(parts[1].trim(), language);
	}
});
