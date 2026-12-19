<script context="module">
	export const isPublishing = writable(false);
	export const remountAddonScroller = writable(false);
</script>

<script>
	import { _ } from 'svelte-i18n';
	import Modal from '../components/Modal.svelte';
	import { CircleAlert, CloudUpload, Cross, File, Folder, LinkOut } from 'akar-icons-svelte';
	import { tippyFollow, tippy } from '../tippy';
	import * as dialog from '@tauri-apps/plugin-dialog';
	import { invoke } from '@tauri-apps/api/core';
	import { playSound } from '../sounds';
	import FileBrowser from './FileBrowser.svelte';
	import { writable } from 'svelte/store';
	import { Transaction } from '../transactions';
	import filesize from 'filesize';
	import Loading from './Loading.svelte';
	import AddonThumbnail from './AddonThumbnail.svelte';
	import { translateError } from '../i18n';
	import { Steam } from '../steam';
	import { onMount } from 'svelte';
	import WORKSHOP_TAGS from '../workshop-tags.json';
	import { changedFields, isComplete, uploadRequest } from '../upload-request';

	export let updatingAddon = null;
	export let preparePublish;

	function togglePreparePublish() {
		$preparePublish = !$preparePublish;
	}

	let vpkIconPath = null;
	let vpkIconBase64;
	let vpkEntries = writable([]);
	let vpkSize;
	let ignoreGlobs = AppSettings.ignore_globs;

	const VISIBILITIES = ['private', 'unlisted', 'friends-only', 'public'];
	const ALL_TAGS = Object.values(WORKSHOP_TAGS).flat();

	let title = '';
	let description = '';
	let visibility = 'private';
	let tags = [];
	let changes = '';

	let upscale = AppSettings.upscale_addon_icon;
	let canUpscale = false;

	let pathInput;
	let pathInputContainer;
	let pathValue = '';
	let pathFailMessage = null;
	function browseAddon(options) {
		dialog.open(options).then(path => {
			if (path && path.length > 0) {
				checkPath(path);
			}
		});
	}

	function browseIcon() {
		dialog.open({

			filters: [{
				extensions: ['jpg', 'jpeg', 'png', 'gif'],
				name: $_('icon_file_pick')
			}]

		}).then(path => {
			if (path) {
				invoke('verify_icon', { path }).then(([base64, can_upscale]) => {
					canUpscale = can_upscale;
					vpkIconPath = path;
					vpkIconBase64 = base64;
				}, transactionId => new Transaction(transactionId, () => ''));
			}
		});
	}
	function removeIcon() {
		vpkIconPath = null;
		vpkIconBase64 = null;
		canUpscale = false;
	}

	let latestPathCheck = 0;
	function checkPath(path, successSound) {
		const pathCheck = ++latestPathCheck;
		return invoke('check_addon', { path }).then(([entries, size]) => {
			if (pathCheck !== latestPathCheck) return;

			$vpkEntries = entries;
			vpkSize = size;

			pathFailMessage = null;
			tippyFollow(pathInputContainer, pathFailMessage);

			pathValue = path;

			if (successSound) playSound('success');

		}, (err) => {
			if (pathCheck !== latestPathCheck) return;

			$vpkEntries = [];
			pathValue = pathInput.value;
			pathFailMessage = translateError(err);

			tippyFollow(pathInputContainer, pathFailMessage);
			playSound('error');

			pathValue = path;

		});
	}

	async function onPathChanged(path, playSound) {
		if (path.length > 0) {
			await checkPath(path, playSound);
		} else {
			pathFailMessage = null;
			tippyFollow(pathInputContainer, pathFailMessage);
			pathValue = '';
		}
	}

	$: publishedFields = $updatingAddon && {
		...$updatingAddon,
		tags: $updatingAddon.tags.filter(tag => ALL_TAGS.includes(tag)),
	};
	$: request = uploadRequest({
		path: pathValue,
		preview: vpkIconPath,
		upscale: canUpscale && upscale,
		title,
		description,
		visibility,
		tags,
		changes,
	}, publishedFields);
	$: readyForPublish = pathFailMessage === null && isComplete(request);
	$: changedFieldNames = changedFields(request).map(field => $_('fields.' + field)).join(', ');

	function openEntry(path) {
		if (pathValue.toLowerCase().endsWith('.vpk')) {
			invoke('extract_preview_entry', { vpkPath: pathValue, entryPath: path })
				.then(transactionId => new Transaction(transactionId, () => $_('extracting')));
		} else {
			invoke('open', { path: pathValue + PATH_SEPARATOR + path });
		}
	}

	function openAddon() {
		invoke('open', { path: pathValue });
	}

	async function ignoreKeyPress(e) {
		if (e.which === 13 || e.keyCode === 13 || e.key === 'Enter') {
			e.preventDefault();
			const ignore = this.value.trim();
			if (ignore.length > 0 && AppSettings.ignore_globs.findIndex(s => s === ignore) === -1) {
				AppSettings.ignore_globs.push(ignore);
				ignoreGlobs = AppSettings.ignore_globs;
				await invoke('update_settings', { settings: AppSettings });
				if (pathValue.length > 0) checkPath(pathValue);
			}
			this.value = '';
		}
	}
	async function removeIgnore() {
		const ignore = this.innerText;
		const index = AppSettings.ignore_globs.findIndex(s => s === ignore);
		if (index !== -1) {
			AppSettings.ignore_globs.splice(index, 1);
			ignoreGlobs = AppSettings.ignore_globs;
			await invoke('update_settings', { settings: AppSettings });
			if (pathValue.length > 0) checkPath(pathValue);
		}
	}

	function upload(request) {
		$isPublishing = true;
		playSound('success');

		invoke('publish', { request }).then(transactionId => {
			const transaction = new Transaction(transactionId, transaction => {
				return $_(transaction.status ?? 'PUBLISH_STARTING', { values: {
					pct: transaction.progress,
					data: filesize((transaction.progress / 100) * vpkSize),
					dataTotal: filesize(vpkSize)
				}});
			});

			transaction.listen(event => {
				if (event.finished) {
					$remountAddonScroller = true;
					Steam.MyWorkshop = [];
				}

				if (event.finished || event.error || event.cancelled) {
					$isPublishing = false;
				}
			});
		}, error => {
			$isPublishing = false;
			throw error;
		});
	}

	function publish() {
		if (readyForPublish && !$isPublishing) upload(request);
	}

	function publishIcon() {
		if ($isPublishing || !vpkIconPath || !$updatingAddon) return;
		upload({ id: $updatingAddon.id, preview: vpkIconPath, upscale: canUpscale && upscale });
	}

	onMount(() => updatingAddon.subscribe(async updatingAddon => {
		vpkIconPath = null;
		vpkIconBase64 = updatingAddon?.previewUrl ?? null;
		canUpscale = false;
		upscale = AppSettings.upscale_addon_icon;

		title = updatingAddon?.title ?? '';
		description = updatingAddon?.description ?? '';
		visibility = updatingAddon?.visibility ?? 'private';
		tags = updatingAddon?.tags.filter(tag => ALL_TAGS.includes(tag)) ?? [];
		changes = '';

		latestPathCheck++;
		$vpkEntries = [];
		vpkSize = 0;
		pathValue = '';
		pathFailMessage = null;
		const lastPath = updatingAddon && AppSettings.my_workshop_local_paths[updatingAddon.id];
		if (lastPath) await onPathChanged(lastPath);
	}));
</script>

<Modal id="prepare-publish" active={$preparePublish} cancel={togglePreparePublish}>
	<div id="details-container" class="hide-scroll">
		{#if $updatingAddon}
			<div id="ws-link"><a class="color" href="https://steamcommunity.com/sharedfiles/filedetails/?id={$updatingAddon.id}" target="_blank">{$_('workshop_page')}<LinkOut size=".8rem"/></a></div>
		{/if}

		<button type="button" id="icon-container" aria-label={$_('browse')} on:click={browseIcon}>
			{#if canUpscale && upscale}
				<div id="addon-icon" class="upscale">
					<img src={vpkIconBase64} alt=""/>
					<img src="/img/default_icon.png" alt=""/>
				</div>
			{:else if vpkIconPath}
				<div id="addon-icon"><img src={vpkIconBase64} alt=""/></div>
			{:else if $updatingAddon}
				<div id="addon-icon"><AddonThumbnail src={vpkIconBase64}/></div>
			{:else}
				<div id="addon-icon"><img src="/img/default_icon.png" alt=""/></div>
			{/if}
		</button>
		<div id="icon-browse-container">
			{#if vpkIconBase64 && !$updatingAddon}
				<button type="button" id="icon-browse" class="btn" on:click={removeIcon}><Cross size="1rem"/>{$_('remove_icon')}</button>
			{:else}
				<button type="button" id="icon-browse" class="btn" on:click={browseIcon}><Folder size="1rem"/>{$_('browse')}</button>
			{/if}
			{#if $updatingAddon && !$isPublishing}
				<button type="button" class="btn primary icon-only" aria-label={$_('publish_icon')} on:click={publishIcon} use:tippy={$_('publish_icon')} class:disabled={vpkIconPath == null} aria-disabled={vpkIconPath == null}><CloudUpload size="1rem"/></button>
			{/if}
		</div>
		<p>{$_('icon_instructions')}</p>
		<div id="upscale-container">
			<label class:disabled={!canUpscale}>
				<input type="checkbox" id="upscale" bind:checked={upscale} disabled={!canUpscale}/>
				{$_('upscale_addon_icon')}
			</label>
		</div>

		<div class="path-container" bind:this={pathInputContainer}>
			{#if pathFailMessage}
				<span class="path-error"><CircleAlert size="1.2rem"/></span>
			{/if}
			<input type="text" dir="ltr" class:error={pathFailMessage?.length > 0} bind:this={pathInput} id="path" placeholder={$_('addon_path')} required on:change={() => onPathChanged(pathInput.value, true)} value={pathValue}/>
			<button type="button" class="btn icon-only" aria-label={$_('browse_folder')} on:click={() => browseAddon({ directory: true })} use:tippy={$_('browse_folder')}><Folder size="1rem"/></button>
			<button type="button" class="btn icon-only" aria-label={$_('browse_vpk')} on:click={() => browseAddon({ filters: [{ extensions: ['vpk'], name: 'VPK' }] })} use:tippy={$_('browse_vpk')}><File size="1rem"/></button>
		</div>

		<input type="text" id="title" dir="auto" placeholder={$_('addon_title')} aria-label={$_('fields.title')} maxlength="128" bind:value={title}/>

		<select id="visibility" aria-label={$_('fields.visibility')} bind:value={visibility}>
			{#each VISIBILITIES as choice}
				<option value={choice}>{$_('visibility.' + choice)}</option>
			{/each}
		</select>

		{#if $updatingAddon}
			<button type="button" class="btn primary" on:click={publish} class:disabled={!readyForPublish || $isPublishing} aria-disabled={!readyForPublish || $isPublishing} use:tippyFollow={$_('update_warning', { values: { title: $updatingAddon.title, id: $updatingAddon.id, fields: changedFieldNames || '-' } })}>
				{#if $isPublishing}
					<Loading size="1.1rem"/>
				{:else}
					<CloudUpload size="1.1rem"/>{$_('update_exclamation')}
				{/if}
			</button>
		{:else}
			<button type="button" class="btn primary" on:click={publish} class:disabled={!readyForPublish || $isPublishing} aria-disabled={!readyForPublish || $isPublishing}>
				{#if $isPublishing}
					<Loading size="1.1rem"/>
				{:else}
					<CloudUpload size="1.1rem"/>{$_('publish_exclamation')}
				{/if}
			</button>
		{/if}
	</div>

	<div id="middle-column">
		<FileBrowser fileSelect={path => onPathChanged(path)} background={true} browsePath={pathValue.length > 0 ? pathValue : null} entriesList={vpkEntries} {openEntry} open={openAddon} size={vpkSize}/>

		<textarea dir="auto" placeholder={$_('addon_description')} aria-label={$_('fields.description')} maxlength="7999" bind:value={description}></textarea>
		{#if $updatingAddon}
			<textarea dir="auto" placeholder={$_('changelog')} aria-label={$_('changelog')} maxlength="7999" bind:value={changes}></textarea>
		{/if}
	</div>

	<div id="right-column">
		<div class="title">{$_('fields.tags')}</div>
		<div id="tags" class="panel">
			{#each Object.entries(WORKSHOP_TAGS) as [group, groupTags]}
				<fieldset>
					<legend>{$_('tag_groups.' + group)}</legend>
					{#each groupTags as tag}
						<label><input type="checkbox" value={tag} bind:group={tags}/>{tag}</label>
					{/each}
				</fieldset>
			{/each}
		</div>

		<div class="title">{$_('ignored_file_patterns')}</div>
		<input type="text" dir="ltr" placeholder={$_('add_ellipsis')} on:keypress={ignoreKeyPress}/>
		<div id="ignore" class="panel" dir="ltr">
			{#each ignoreGlobs as ignore}
				<button type="button" on:click={removeIgnore}>{ignore}</button>
			{/each}
			{#each window.DEFAULT_IGNORE_GLOBS as ignore}
				<div class="default" use:tippyFollow={$_('ignored_for_convenience')}>{ignore}</div>
			{/each}
		</div>
	</div>
</Modal>

<style>
	:global(#prepare-publish > div) {
		display: flex;
		width: 70rem;
		min-height: 0;
		height: min-content;
		padding: var(--space-5);
	}
	@media (max-width: 70rem), (max-height: 44rem) {
		:global(#prepare-publish > .hide-scroll) {
			width: 100%;
			height: 100%;
			margin: 0;
			max-width: 100%;
			max-height: 100%;
		}
	}
	#details-container {
		width: 18rem;
		padding-inline-end: var(--space-1);
		display: flex;
		flex-direction: column;
	}
	#details-container > *:not(:last-child) {
		margin-bottom: var(--space-3);
	}
	#details-container > * {
		flex-shrink: 0;
	}
	#middle-column {
		flex: 1;
		margin-inline-start: var(--space-5);
		margin-inline-end: var(--space-5);
		display: flex;
		flex-direction: column;
		min-width: 13rem;
	}
	#middle-column > :global(#file-browser) {
		border: 1px solid var(--border);
		border-radius: var(--radius-md);
		overflow: hidden;
		flex: 1;
		flex-basis: 0;
	}

	.path-container {
		display: flex;
		gap: var(--space-2);
	}
	.path-error {
		display: flex;
		align-items: center;
		color: var(--status-danger-text);
	}
	.path-container > input {
		flex: 1;
		width: 0;
		font-family: var(--font-mono);
	}

	#icon-container {
		display: block;
		width: 100%;
		overflow: hidden;
		background-color: var(--bg-sidebar);
		border: 1px solid var(--border);
		border-radius: var(--radius-md);
	}
	#icon-container:hover {
		border-color: var(--border-strong);
	}
	#icon-browse-container {
		display: flex;
		gap: var(--space-2);
	}
	#icon-browse {
		flex: 1;
	}
	#addon-icon {
		width: 100%;
		height: 15rem;
		position: relative;
		max-height: 100%;
	}
	#addon-icon > img {
		background-image: url('/img/transparency.svg');
		margin: auto;
		inset: 0;
		max-width: 100%;
		max-height: 100%;
		display: block;
	}
	#addon-icon > :global(.thumbnail) {
		height: 100%;
	}
	#addon-icon:not(.upscale) > img {
		position: absolute;
	}
	#addon-icon.upscale {
		width: max-content;
		margin: auto;
	}
	#addon-icon.upscale img {
		height: 100%;
	}
	#addon-icon.upscale > img:first-child {
		position: absolute;
		width: 100%;
	}
	#addon-icon.upscale > img:last-child {
		opacity: 0;
	}

	p {
		white-space: pre-line;
		line-height: 1.5;
		margin-top: 0;
		font-size: .9em;
		text-align: center;
		color: var(--text-secondary);
	}

	#right-column {
		display: flex;
		flex-direction: column;
		width: 14rem;
	}
	#right-column > .title {
		font-weight: 600;
		margin-bottom: var(--space-2);
	}
	#tags {
		flex: 2;
		margin-bottom: var(--space-4);
		padding: var(--space-3);
	}
	#tags fieldset {
		border: none;
		padding: 0;
		margin: 0 0 var(--space-3) 0;
	}
	#tags legend {
		color: var(--accent);
		font-size: .8em;
		font-weight: 600;
		margin-bottom: var(--space-1);
	}
	#tags label {
		display: flex;
		align-items: center;
		padding: 3px 0;
		font-size: .9em;
		cursor: pointer;
	}
	#tags label:hover {
		color: var(--accent-hover);
	}
	#tags input {
		margin: 0;
		margin-inline-end: var(--space-2);
	}
	#ignore {
		flex: 1;
		margin-top: var(--space-2);
	}
	#tags, #ignore {
		flex-basis: 0;
		overflow: auto;
	}
	#ignore > * {
		display: block;
		width: 100%;
		padding: 6px var(--space-2);
		font-family: var(--font-mono);
		font-size: .8em;
		text-align: start;
		word-break: break-all;
	}
	#ignore > *:not(:last-child) {
		border-bottom: 1px solid var(--border);
	}
	#ignore > button:hover {
		background-color: var(--surface-hover);
	}
	#ignore > button:focus-visible {
		outline-offset: -2px;
	}
	#ignore > .default {
		color: var(--text-muted);
	}

	#upscale-container > label.disabled {
		color: var(--text-muted);
	}
	#upscale-container > label:not(.disabled) {
		cursor: pointer;
	}
	#upscale-container > label {
		display: flex;
		justify-content: center;
		font-size: .9em;
	}
	#upscale-container input {
		margin-inline-end: var(--space-2);
	}

	textarea {
		height: 9rem;
		margin-top: var(--space-3);
		resize: none;
	}

	#ws-link {
		text-align: center;
	}
	#ws-link :global(.icon) {
		margin-inline-start: .2rem;
	}
</style>
