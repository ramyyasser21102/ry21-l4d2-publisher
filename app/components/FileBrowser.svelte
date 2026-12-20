<script>
	import { getFileTypeInfo } from '../steam.js';
	import { _ } from 'svelte-i18n';
	import filesize from 'filesize';
	import { tippyFollow } from '../tippy.js';
	import Icon from './Icon.svelte';
	import * as icons from '../icons.js';
	import { ContentCopyIcon, CreateNewFolderIcon, ExpandLessIcon, FolderIcon } from '../icons.js';
	import { afterUpdate, onDestroy, tick } from 'svelte';
	import { clickOnEnter } from '../keyboard';
	import Dead from './Dead.svelte';
	import * as dialog from '@tauri-apps/plugin-dialog';

	export let browsePath;
	export let entriesList = null;
	export let openEntry;
	export let open;
	export let size;
	export let background = false;
	export let fileSelect = null;

	let browsing;
	let total_files = 0;
	let entries = {
		dirs: Object.create(null),
		files: [],
		path: '',
	};

	function initBrowser() {
		browsing = undefined;
		total_files = 0;
		entries = {
			dirs: Object.create(null),
			files: [],
			path: '',
		};

		for (let i = 0; i < $entriesList.length; i++) {
			const entry = $entriesList[i];
			const components = entry.path.split('/');
			let path = entries;
			let path_str = '';
			for (let k = 0; k < components.length-1; k++) {
				const component = components[k];
				path_str += (k > 0 ? '/' : '') + component;

				if (!(component in path.dirs))
					path.dirs[component] = {
						dirs: Object.assign(Object.create(null), { '../': path }),
						files: [],
						path: path_str
					};

				path = path.dirs[component];
			}

			const name = components[components.length-1];
			const [icon, type, extension] = getFileTypeInfo(name);

			path.files.push({
				path: entry.path,
				name,
				icon,
				type,
				extension,
				size: entry.size,
				typeTip: $_('file_types.' + type, { values: { extension } }),
			});

			total_files++;
		}

		browsing = createDirShortcuts(entries, '');
	}

	function createDirShortcuts(entries, path) {
		let i = 0; let _dir;
		for (let dir in entries.dirs) {
			if (dir === '../') continue;
			i++; _dir = dir;
			entries.dirs[dir] = createDirShortcuts(entries.dirs[dir], path + (path.length > 0 ? '/' : '') + dir);
			entries.dirs[dir].dirs['../'] = entries;
		}
		if (entries.files.length === 0 && i === 1 && path !== '') {
			let dir = entries.dirs[_dir];
			if (!("shortcut" in dir)) {
				dir.shortcut = path;
				dir.shortcut_dest = _dir;
			}
			return dir;
		}
		return entries;
	}

	let entriesContainer;
	let pathContainer;
	function scrollPath() {
		if (!pathContainer) return;
		pathContainer.scrollTo({
			left: pathContainer.scrollWidth,
			behavior: 'smooth'
		});
	}
	afterUpdate(scrollPath);

	function browseDirectory() {
		const path = this.dataset.path;
		browsing = browsing.dirs[path];
		tick().then(() => entriesContainer.querySelector('tr')?.focus());
	}

	function goUp() {
		if ("../" in browsing.dirs) {
			browsing = browsing.dirs['../'];
		}
	}

	function selectFile() {
		dialog.open({ directory: true }).then(path => {
			if (path && path.length > 0) {
				fileSelect(path);
			}
		});
	}

	function copy() {
		let path = pathContainer.innerText.trim();
		if (path.length > 0) {
			if (PATH_SEPARATOR !== '/') {
				path = path.replace(/\//g, PATH_SEPARATOR);
			}
			navigator.clipboard.writeText(path);
		}
	}

	function countDirs(dirs) {
		let count = 0;
		for (let dir in dirs) {
			if (dir === '../') continue;
			count++;
		}
		return count;
	}

	if (browsePath) initBrowser();
	if (entriesList && entriesList.subscribe) {
		onDestroy(entriesList.subscribe(initBrowser));
	}
</script>

<main id="file-browser">
	<div id="nav">
		{#if browsePath}
			<button type="button" class="control" aria-label=".." on:click={goUp}><Icon svg={ExpandLessIcon} size="1rem"/></button>
			<div id="path" class="select hide-scroll" dir="ltr" bind:this={pathContainer}>
				{#if browsing}
					{browsePath.replace(/\\/g, '/')}{browsing.path.length > 0 ? '/' : ''}{browsing.path}
				{:else}
					{browsePath.replace(/\\/g, '/')}
				{/if}
			</div>
			<button type="button" class="control" aria-label={$_('copy_path')} on:click={copy} use:tippyFollow={$_('copy_path')}><Icon svg={ContentCopyIcon} size="1rem"/></button>
			<button type="button" class="control" aria-label={$_('open_addon_location')} on:click={open} use:tippyFollow={$_('open_addon_location')}><Icon svg={FolderIcon} size="1rem"/></button>
		{:else}
			<div id="path" class="select hide-scroll" bind:this={pathContainer}>
				<div style="text-align:center">{$_('file_browser')}</div>
			</div>
		{/if}
	</div>

	<div id="entries" class="hide-scroll" class:background={background} bind:this={entriesContainer}>
		{#if !browsePath && fileSelect}
			<button type="button" id="file-select" on:click={selectFile}>
				<div>
					<Icon svg={CreateNewFolderIcon} size="4rem"/>
					<div>{$_('file_browser_select')}</div>
				</div>
			</button>
		{:else if total_files === 0}
			<div id="no-files">
				<div>
					<Dead size="4rem"/>
					<div>{$_('no_files_found')}</div>
				</div>
			</div>
		{:else}
			<table>
				<tbody>
					{#each Object.entries(browsing.dirs) as [dir, entries]}
						{#if dir !== "../"}
							<tr tabindex="0" on:keydown={clickOnEnter} on:click={browseDirectory} data-path={dir}>
								<td><span class="type" use:tippyFollow={$_('file_types.folder')}><Icon svg={FolderIcon} size="16"/></span></td>
								<td colspan="3">
									{#if entries.shortcut}
										<span dir="ltr"><span class="shortcut">{entries.shortcut}/</span><span>{entries.shortcut_dest}</span></span>
									{:else}
										<span dir="ltr">{dir}</span>
									{/if}
								</td>
							</tr>
						{/if}
					{/each}
					{#each browsing.files as entry}
						<tr tabindex="0" on:keydown={clickOnEnter} on:click={() => openEntry(entry.path)}>
							<td><span class="type" use:tippyFollow={entry.typeTip}><Icon svg={icons[entry.icon]} size="16"/></span></td>
							<td><span dir="ltr">{entry.name}</span></td>
							<td><span>{entry.typeTip}</span></td>
							<td><span dir="ltr">{filesize(entry.size)}</span></td>
						</tr>
					{/each}
				</tbody>
			</table>
		{/if}
	</div>

	<div id="ribbon">
		{total_files === 1 ? $_('items_one') : $_('items_num', { values: { n: total_files } })}&nbsp;&nbsp;∣&nbsp;&nbsp;{$_('items_shown', { values: { n: browsing.files.length + countDirs(browsing.dirs) } })}&nbsp;&nbsp;∣&nbsp;&nbsp;<bdi dir="ltr">{filesize(size ?? 0)}</bdi>
	</div>
</main>

<style>
	#file-browser {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
	}
	#entries {
		flex: 1;
		height: 0;
	}
	#entries.background {
		background-color: var(--bg-sidebar);
	}
	#entries > table {
		border-collapse: collapse;
		width: 100%;
		font-size: .85em;
	}
	#entries > table tr {
		cursor: pointer;
		border-bottom: 1px solid var(--border);
		transition: background-color .1s;
	}
	#entries > table tr:focus-visible {
		outline-offset: -2px;
	}
	#entries > table tr:hover {
		background-color: var(--surface-hover);
	}
	#entries > table tr:active {
		background-color: var(--surface);
		box-shadow: var(--selected-marker);
	}
	#entries > table td {
		padding: 6px var(--space-2);
		vertical-align: top;
	}
	#entries > table td:nth-child(2) {
		padding-inline-start: 0;
		word-break: break-all;
		font-family: var(--font-mono);
	}
	#entries > table td:nth-child(3) {
		text-align: end;
		color: var(--text-secondary);
	}
	#entries > table td:nth-child(4) {
		text-align: end;
		font-family: var(--font-mono);
	}
	#entries > table td:nth-child(1), #entries > table td:nth-child(4) {
		width: 1px;
		white-space: nowrap;
	}
	#entries .type {
		display: flex;
		color: var(--text-secondary);
	}
	#entries .shortcut {
		color: var(--text-muted);
	}

	#nav {
		background-color: var(--surface);
		border-bottom: 1px solid var(--border);
		font-size: .8em;
		display: flex;
	}
	#nav .control {
		display: flex;
		align-items: center;
		padding: 0 var(--space-3);
		color: var(--text-secondary);
	}
	#nav .control:hover {
		background-color: var(--surface-hover);
		color: var(--text);
	}
	#nav .control:focus-visible {
		outline-offset: -2px;
	}
	#path {
		padding: var(--space-2) var(--space-3);
		flex: 1;
		white-space: nowrap;
		width: 0;
		font-family: var(--font-mono);
		scrollbar-width: none;
	}
	#ribbon {
		font-family: var(--font-mono);
		font-size: .75em;
		text-align: center;
		padding: var(--space-2);
		background-color: var(--surface);
		border-top: 1px solid var(--border);
		color: var(--text-secondary);
	}

	#file-select, #no-files {
		display: flex;
		width: 100%;
		height: 100%;
		align-items: center;
		justify-content: center;
		padding: var(--space-4);
		color: var(--text-muted);
	}
	#file-select:hover {
		color: var(--accent);
	}
	#file-select:focus-visible {
		outline-offset: -4px;
	}
	#file-select > div, #no-files > div {
		text-align: center;
	}
	#file-select > div > div, #no-files > div > div {
		font-size: 1.15em;
	}
	#file-select > div > :global(.icon), #no-files > div > :global(.dead) {
		margin-bottom: var(--space-3);
	}
</style>
