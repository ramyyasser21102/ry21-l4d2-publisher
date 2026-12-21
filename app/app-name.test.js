import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';

const read = file => fs.readFileSync(new URL(`../${file}`, import.meta.url), 'utf8');

test('no file that shows the app name still has the old one', () => {
	const files = [
		'README.md', 'package.json', 'app/index.html', 'app/components/NavSidebar.svelte', 'app/components/Settings.svelte', 'app/components/Credits.svelte', 'app/components/About.svelte',
		'src-tauri/Cargo.toml', 'src-tauri/tauri.conf.json', 'src-tauri/src/cli.rs', 'src-tauri/src/main.rs',
		'src-tauri/src/steam/mod.rs', '.github/workflows/release.yml',
	];
	for (const file of files) assert.doesNotMatch(read(file), /l4d2[ -]publisher|ry21-/i, file);
});

test('updates still replace version 1 and find its settings', () => {
	const config = JSON.parse(read('src-tauri/tauri.conf.json'));
	assert.equal(config.productName, 'Workshop Publisher');
	assert.equal(config.identifier, 'com.ry21.workshop-publisher');
	assert.equal(config.bundle.windows.wix.upgradeCode, 'B1D488BC-D416-4610-9814-EC70B5E630D7');
	assert.match(read('src-tauri/src/appdata.rs'), /let old = base\.join\("l4d2publisher"\);/);
});

test('the installer removes the shortcuts of version 1 and names it nowhere else', () => {
	const lines = read('src-tauri/msi/msi.wxs').split('\n').filter(line => /l4d2[ -]publisher/i.test(line)).map(line => line.trim());
	assert.deepEqual(lines, [
		'<Directory Id="OldInstallFolder" Name="L4D2 Publisher"/>',
		'<RemoveFile Id="OldShortcut" Directory="ProgramMenuFolder" Name="L4D2 Publisher.lnk" On="install"/>',
		'<RemoveFile Id="OldUninstallShortcut" Directory="OldInstallFolder" Name="Uninstall L4D2 Publisher.lnk" On="install"/>',
	]);
});
