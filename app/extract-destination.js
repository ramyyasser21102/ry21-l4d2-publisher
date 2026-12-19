const KNOWN_FOLDERS = { tmp: 'Temp', addons: 'Addons', downloads: 'Downloads' };

export function extractDestination(choice, path, createFolder) {
	if (choice === 'browse') return createFolder ? { NamedDirectory: path } : { Directory: path };
	return KNOWN_FOLDERS[choice];
}

export function destinationFolder(destination, folders, separator) {
	if (typeof destination === 'object') return destination.NamedDirectory ?? destination.Directory;
	if (destination === 'Temp') return folders.temp_dir;
	if (destination === 'Downloads') return folders.downloads_dir ?? '';
	return folders.game_dir ? [folders.game_dir, ...folders.game.addons_folder.split('/')].join(separator) : '';
}
