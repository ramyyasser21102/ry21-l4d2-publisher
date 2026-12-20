const KNOWN_FOLDERS = { extracted: 'Extracted', addons: 'Addons' };

export function extractDestination(choice, path, createFolder) {
	if (choice === 'browse') return createFolder ? { NamedDirectory: path } : { Directory: path };
	return KNOWN_FOLDERS[choice];
}

export function destinationFolder(destination, folders, separator) {
	if (typeof destination === 'object') return destination.NamedDirectory ?? destination.Directory;
	if (destination === 'Extracted') return folders.extracted_dir ?? '';
	return folders.game_dir ? [folders.game_dir, ...folders.game.addons_folder.split('/')].join(separator) : '';
}
