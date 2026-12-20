import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';

const read = path => fs.readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const appFiles = (folder = 'app') => fs.readdirSync(new URL(`../${folder}/`, import.meta.url), { withFileTypes: true })
	.flatMap(entry => entry.isDirectory() ? appFiles(`${folder}/${entry.name}`) : /\.(svelte|js)$/.test(entry.name) ? [`${folder}/${entry.name}`] : []);

test('no file uses the old icon pack or the old file type pictures', () => {
	for (const file of appFiles()) {
		if (file.endsWith('.test.js')) continue;
		assert.doesNotMatch(read(file), /akar-icons-svelte|silkicons/, file);
	}
	assert.ok(!('akar-icons-svelte' in { ...JSON.parse(read('package.json')).dependencies, ...JSON.parse(read('package.json')).devDependencies }));
});

test('every icon is a Material outlined icon that exists', () => {
	const imports = [...read('app/icons.js').matchAll(/'@material-design-icons\/svg\/([\w-]+)\/(\w+)\.svg\?raw'/g)];
	assert.ok(imports.length > 20);
	for (const [, style, name] of imports) {
		assert.equal(style, 'outlined', name);
		assert.ok(fs.existsSync(new URL(`../node_modules/@material-design-icons/svg/outlined/${name}.svg`, import.meta.url)), name);
	}
});

test('text symbols are not used as icons', () => {
	for (const file of ['app/components/Navbar.svelte', 'app/components/Credits.svelte']) assert.doesNotMatch(read(file), /[✔❌★]/u, file);
});
