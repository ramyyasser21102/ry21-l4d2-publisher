<script>
	import { trimPath } from '../steam.js';
	import { _ } from 'svelte-i18n';
	import { tippy } from '../tippy.js';
	import { Box, Folder, Download, FolderAdd } from 'akar-icons-svelte';
	import { invoke } from '@tauri-apps/api/core';
	import Modal from './Modal.svelte';
	import * as dialog from '@tauri-apps/plugin-dialog';
	import { extractDestination } from '../extract-destination.js';

	export let active;
	export let text;
	export let callback;
	export let cancel = null;
	export let extractedName = null;
	export let forceCreateFolder = false;

	let extractPath = [null, null, AppSettings.create_folder_on_extract];
	let extractPathInput;

	function computeExtractPath(click) {
		if (!click) {
			if (extractPathInput.value.length !== 0) return;
			if (extractPath[0]) return;
		}

		const dest = click ? this.dataset.dest : null;
		switch(this.dataset.dest) {
			case 'tmp':
				extractPath = [dest, trimPath(AppData.temp_dir) + PATH_SEPARATOR + 'l4d2publisher', AppSettings.create_folder_on_extract];
				break;

			case 'addons':
				extractPath = [dest, trimPath(AppData.game_dir) + PATH_SEPARATOR + 'left4dead2' + PATH_SEPARATOR + 'addons', AppSettings.create_folder_on_extract];
				break;

			case 'downloads':
				extractPath = [dest, trimPath(AppData.downloads_dir), AppSettings.create_folder_on_extract];
				break;

			default:
				extractPath = [null, null, AppSettings.create_folder_on_extract];
		}

		extractPathInput.value = '';
	}
	function extractDestHover() {
		if (this === extractPathInput) {
			if (this.value.length === 0) {
				extractPath = [null, null, AppSettings.create_folder_on_extract];
			} else {
				extractPath = ['browse', trimPath(this.value), AppSettings.create_folder_on_extract];
			}
		} else {
			computeExtractPath.call(this, false);
		}
	}
	function extractDestInputted() {
		if (this.value === "" || (extractPath[0] !== null && extractPath[0] !== 'browse')) return;
		extractPath = ['browse', trimPath(this.value), AppSettings.create_folder_on_extract];
		this.value = '';
	}
	function extractDestFocused() {
		if (!!extractPath[0]) {
			this.value = extractPath[1];
		}
	}
	function extractDestLostFocus() {
		if (this.value.length > 0 && !!extractPath[1]) {
			this.value = '';
		}
	}
	function extractDestHoverLeave() {
		if (extractPathInput.value.length !== 0) return;
		if (extractPath[0] === null) {
			extractPath = [null, null, AppSettings.create_folder_on_extract];
		}
	}
	function updateExtractDest() {
		if (this.dataset.dest === extractPath[0]) {
			extractPath = [null, null, AppSettings.create_folder_on_extract];
		} else {
			computeExtractPath.call(this, true);
		}
	}
	function extractDestBrowse() {
		if ('browse' === extractPath[0]) {
			extractPath = [null, null, AppSettings.create_folder_on_extract];
		} else {
			dialog.open({
				defaultPath: AppSettings.destinations[0],
				directory: true,
			}).then(path => {
				if (!!path) extractPath = ['browse', trimPath(path), AppSettings.create_folder_on_extract]
			});
		}
	}
	function extractableHistoryPath() {
		extractPath = ['browse', trimPath(this.textContent), AppSettings.create_folder_on_extract];
	}
	function createFolderUpdated() {
		AppSettings.create_folder_on_extract = this.checked;
		extractPath = [extractPath[0], extractPath[1], this.checked];
		invoke('update_settings', { settings: AppSettings });
	}

	function doCallback() {
		const [choice, path, createFolder] = extractPath;
		if (choice) callback(extractDestination(choice, path, forceCreateFolder || createFolder));
	}
</script>

<Modal id="destination-select" cancel={cancel} active={active} padding="1.5rem">
	<h1>{$_('extract_where_to')}</h1>
	<h4>{$_('extract_overwrite_warning')}</h4>

	<input type="text" dir="ltr" name="path" on:input={extractDestHover} on:focus={extractDestFocused} on:blur={extractDestLostFocus} on:change={extractDestInputted} bind:this={extractPathInput} placeholder={extractPath[0] ? (extractPath[1] + ((forceCreateFolder || extractPath[2]) ? (PATH_SEPARATOR + (extractedName ?? 'addon_name')) : '')) : (extractedName ?? 'addon_name')}/>

	{#if extractPath[0] === 'browse' && !forceCreateFolder}
		<div id="checkbox">
			<label>
				<input type="checkbox" id="named" name="named" on:change={createFolderUpdated} checked={AppSettings.create_folder_on_extract}>
				<span>{$_('create_folder')}</span>
			</label>
		</div>
	{/if}

	<div id="destinations">
		<button type="button" class="destination" class:active={extractPath[0] === 'browse'} on:hover={extractDestHover} on:click={extractDestBrowse} data-dest="browse">
			<Folder/>
			<div>{$_('browse')}</div>
		</button>

		<button type="button" class="destination" disabled={!AppData.temp_dir} class:active={extractPath[0] === 'tmp'} use:tippy={$_('extract_open_tip')} on:mouseover={extractDestHover} on:click={updateExtractDest} on:mouseleave={extractDestHoverLeave} data-dest="tmp">
			<FolderAdd/>
			<div>{$_('open')}</div>
		</button>

		<button type="button" class="destination" disabled={!AppData.game_dir} class:active={extractPath[0] === 'addons'} on:mouseover={extractDestHover} on:mouseleave={extractDestHoverLeave} on:click={updateExtractDest} data-dest="addons">
			<Box/>
			<div>{$_('addons_folder')}</div>
		</button>

		<button type="button" class="destination" disabled={!AppData.downloads_dir} class:active={extractPath[0] === 'downloads'} on:mouseover={extractDestHover} on:mouseleave={extractDestHoverLeave} on:click={updateExtractDest} data-dest="downloads">
			<Download/>
			<div>{$_('downloads_folder')}</div>
		</button>
	</div>

	{#if AppSettings.destinations.length > 0}
		<div id="history" class="panel" dir="ltr">
			{#each AppSettings.destinations as path}
				<button type="button" on:click={extractableHistoryPath} class:active={extractPath[0] === 'browse' && extractPath[1] === path}>{path}</button>
			{/each}
		</div>
	{/if}

	<button type="button" class="btn primary extract" on:click={doCallback} disabled={!extractPath[0]}>{text}</button>
</Modal>

<style>
	:global(#destination-select) {
		text-align: center;
	}

	h1 {
		margin: 0;
		font-size: 1.6em;
	}
	h4 {
		margin-top: var(--space-2);
		margin-bottom: var(--space-4);
		font-family: var(--font-body);
		font-size: .9em;
		font-weight: 400;
		letter-spacing: 0;
		color: var(--status-warning-text);
	}

	#destinations {
		display: grid;
		grid-template-rows: 6.5rem;
		grid-template-columns: repeat(4, 7rem);
		grid-gap: var(--space-3);
	}
	#destinations .destination {
		border-radius: var(--radius-md);
		background-color: var(--surface);
		border: 1px solid var(--border);
		padding: var(--space-3);
		display: flex;
		flex-direction: column;
		justify-content: center;
		align-items: center;
	}
	#destinations .destination:hover {
		background-color: var(--surface-hover);
		border-color: var(--border-strong);
	}
	#destinations .destination:disabled {
		cursor: default;
		pointer-events: none;
		background-color: var(--bg-sidebar);
		color: var(--text-disabled);
	}
	#destinations .destination:active,
	#destinations .destination.active {
		border-color: var(--accent);
		box-shadow: inset 0 0 0 1px var(--accent);
		color: var(--accent);
	}
	#destinations .destination :global(svg) {
		height: 2rem;
		width: 2rem;
		margin-bottom: var(--space-2);
	}
	#destinations .destination > div {
		white-space: nowrap;
	}
	input[type='text'] {
		margin-bottom: var(--space-3);
		font-family: var(--font-mono);
	}
	input[type='text']:placeholder-shown {
		text-align: center;
	}
	#history {
		max-height: 12rem;
		overflow: auto;
		margin-top: var(--space-4);
	}
	#history > button {
		display: block;
		width: 100%;
		padding: 6px var(--space-2);
		font-family: var(--font-mono);
		font-size: .8em;
		text-align: start;
		word-break: break-all;
	}
	#history > button:not(:last-child) {
		border-bottom: 1px solid var(--border);
	}
	#history > button:hover {
		background-color: var(--surface-hover);
	}
	#history > button:focus-visible {
		outline-offset: -2px;
	}
	#history > button.active {
		background-color: var(--surface);
		box-shadow: var(--selected-marker);
		color: var(--accent);
	}
	#checkbox {
		margin-bottom: var(--space-3);
	}
	#checkbox label {
		cursor: pointer;
	}
	#checkbox label > * {
		vertical-align: middle;
	}
	.extract {
		width: 100%;
		margin-top: var(--space-4);
	}
</style>
