const KNOWN_FOLDERS = { tmp: 'Temp', addons: 'Addons', downloads: 'Downloads' };

export function extractDestination(choice, path, createFolder) {
	if (choice === 'browse') return createFolder ? { NamedDirectory: path } : { Directory: path };
	return KNOWN_FOLDERS[choice];
}
