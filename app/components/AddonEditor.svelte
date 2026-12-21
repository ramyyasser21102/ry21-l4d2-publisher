<script>
	import { _ } from 'svelte-i18n';
	import Icon from './Icon.svelte';
	import { ChevronLeftIcon, CloseIcon, CloudUploadIcon, ErrorIcon, FolderIcon, InsertDriveFileIcon, OpenInNewIcon } from '../icons.js';
	import { tippyFollow, tippy } from '../tippy';
	import * as dialog from '@tauri-apps/plugin-dialog';
	import { invoke } from '@tauri-apps/api/core';
	import { getCurrentWindow } from '@tauri-apps/api/window';
	import { playSound } from '../sounds';
	import FileBrowser from './FileBrowser.svelte';
	import { writable } from 'svelte/store';
	import { Transaction } from '../transactions';
	import filesize from 'filesize';
	import Loading from './Loading.svelte';
	import AddonPicker from './AddonPicker.svelte';
	import PolicyDialog from './PolicyDialog.svelte';
	import ShowcaseImages from './ShowcaseImages.svelte';
	import CopyButton from './CopyButton.svelte';
	import Timestamp from './Timestamp.svelte';
	import AddonThumbnail from './AddonThumbnail.svelte';
	import { gameValues, translateError } from '../i18n';
	import { Steam } from '../steam';
	import { onDestroy, onMount } from 'svelte';
	import { isFull, knownTags, toggleTag } from '../tags';
	import { addText } from '../addon-text';
	import { changeCounts, imagesRequest, mergeLoaded, showcaseItems } from '../showcase-images';
	import { closeEditor, editedAddon, hasUnsavedChanges, isPublishing, leaveEditor, refreshWorkshopList } from '../addon-editor';
	import { changedFields, editedFields, isComplete, missingFields, publishedAfter, uploadRequest } from '../upload-request';

	export let addon;

	const VISIBILITIES = ['private', 'unlisted', 'friends-only', 'public'];
	const { id: gameId, format, tags: TAG_GROUPS } = AppData.game;
	const DEFAULT_ICON = `/img/${gameId}/default_icon.png`;
	const SECTIONS = ['details', 'images', 'files', 'release'];
	const SECTION_OF_FIELD = { path: 'files', changes: 'release', images: 'images' };

	let section = addon?.unsentImages ? 'images' : 'details';
	let published = addon && { ...addon, tags: knownTags(addon.tags, TAG_GROUPS) };
	let start = {
		path: '',
		preview: null,
		title: addon?.title ?? '',
		description: addon?.description ?? '',
		visibility: addon?.visibility ?? 'private',
		tags: published?.tags ?? [],
		changes: '',
	};

	let { title, description, visibility, tags, changes } = start;
	let pathValue = (addon && AppSettings.my_workshop_local_paths[addon.id]) ?? '';
	let sendFiles = !addon;
	let pathFailMessage = null;

	let vpkIconPath = null;
	let vpkIconBase64 = addon?.previewUrl ?? null;
	let vpkEntries = writable([]);
	let vpkSize = 0;
	let ignoreGlobs = AppSettings.ignore_globs;

	let upscale = AppSettings.upscale_addon_icon;
	let canUpscale = false;

	function browseAddon(options) {
		dialog.open(options).then(path => {
			if (path && path.length > 0) {
				sendFiles = true;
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

	let showingPolicy = false;
	$: [noticeStart, noticeLink, noticeEnd] = $_('policy.notice').split('|');

	let pickingAddon = false;
	function useDescriptionOf(otherAddon) {
		description = addText(description, otherAddon.description);
		pickingAddon = false;
	}

	let earlierNotes = [];
	let earlierNotesError = null;
	function loadEarlierNotes() {
		invoke('change_notes', { id: published.id }).then(notes => {
			earlierNotes = notes;
			earlierNotesError = null;
		}, error => earlierNotesError = translateError(error));
	}
	if (published) loadEarlierNotes();

	let images = addon ? null : [];
	let showcase = addon?.unsentImages?.items ?? [];
	let imagesError = addon?.unsentImages?.error ?? null;
	let imagesLoadError = null;
	let imagesRequested = false;
	function loadImages() {
		imagesRequested = true;
		imagesLoadError = null;
		invoke('showcase_images', { id: published.id }).then(loaded => {
			images = loaded;
			showcase = mergeLoaded(showcase, loaded);
		}, error => imagesLoadError = translateError(error));
	}
	$: if (section === 'images' && published && !imagesRequested) loadImages();

	let latestPathCheck = 0;
	function checkPath(path, successSound) {
		const pathCheck = ++latestPathCheck;
		pathValue = path;
		return invoke('check_addon', { path }).then(([entries, size]) => {
			if (pathCheck !== latestPathCheck) return;

			$vpkEntries = entries;
			vpkSize = size;
			pathFailMessage = null;
			if (successSound) playSound('success');
		}, error => {
			if (pathCheck !== latestPathCheck) return;

			$vpkEntries = [];
			vpkSize = 0;
			pathFailMessage = translateError(error);
			playSound('error');
		});
	}

	function changePath(path) {
		if (path.length > 0) {
			sendFiles = true;
			return checkPath(path, true);
		}
		latestPathCheck++;
		$vpkEntries = [];
		vpkSize = 0;
		pathValue = '';
		pathFailMessage = null;
	}

	$: form = {
		path: sendFiles ? pathValue : '',
		preview: vpkIconPath,
		upscale: canUpscale && upscale,
		title,
		description,
		visibility,
		tags,
		changes,
		images: imagesRequest(images, showcase),
	};
	$: request = uploadRequest(form, published);
	$: missing = missingFields(request, TAG_GROUPS);
	$: changed = changedFields(request);
	$: canPublish = !$isPublishing && (!sendFiles || pathFailMessage === null) && isComplete(request, TAG_GROUPS);
	$: edited = [...editedFields(form, start), ...(form.images ? ['images'] : [])];
	$: hasUnsavedChanges.set(edited.length > 0);
	$: editedSections = edited.map(field => SECTION_OF_FIELD[field] ?? 'details');
	$: sectionNames = { details: $_('editor.details'), images: $_('fields.images'), files: $_('fields.path'), release: $_('editor.release') };
	$: fieldNames = fields => fields.map(field => $_('fields.' + field)).join(', ');
	$: showcaseChanges = changeCounts(showcase);
	$: imagesSummary = $_('editor.images_summary', { values: showcaseChanges }) + (showcaseChanges.moved ? `, ${$_('editor.new_order')}` : '');
	$: fieldText = (field, values) => {
		if (field === 'visibility') return $_('visibility.' + values.visibility);
		if (field === 'tags') return values.tags.join(', ');
		if (field === 'images') return imagesSummary;
		return values[field];
	};

	function openEntry(path) {
		if (pathValue.toLowerCase().endsWith(`.${format}`)) {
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

	let isOpen = true;
	function saved(request, { id, images_error }) {
		refreshWorkshopList();
		Steam.MyWorkshop = [];
		if (request.id) {
			const previewUrl = request.preview ? vpkIconBase64 : published.previewUrl;
			Steam.replaceWorkshopItem(publishedAfter({ ...published, previewUrl }, request));
		}
		const error = images_error && translateError(images_error);
		if (!isOpen) {
			if (error) new Transaction(-1, () => '').setError('editor.images_failed', error);
			return;
		}
		if (error) playSound('error');
		if (!request.id) {
			if (!error) return closeEditor();
			$editedAddon = { ...publishedAfter({ id, previewUrl: vpkIconBase64 }, request), unsentImages: { items: showcase, error } };
			return;
		}

		published = publishedAfter(published, request);
		start = { ...start, title: published.title, description: published.description, visibility: published.visibility, tags: published.tags };
		if (request.path) sendFiles = false;
		if (request.preview) {
			vpkIconPath = null;
			canUpscale = false;
		}
		if (request.images) {
			imagesError = error;
			if (error) {
				section = 'images';
			} else {
				showcase = showcaseItems(images ?? []);
			}
			loadImages();
		}
		if (request.changes) {
			changes = '';
			loadEarlierNotes();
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
				if (event.finished) saved(request, event.data);
				if ((event.error || event.cancelled) && isOpen && request.id && request.images) loadImages();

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
		if (canPublish) upload(request);
	}

	function publishIcon() {
		if ($isPublishing || !vpkIconPath) return;
		upload({ id: published.id, preview: vpkIconPath, upscale: canUpscale && upscale });
	}

	let page;
	onMount(async () => {
		page.focus();
		if (!pathValue) return;
		if (await invoke('path_exists', { path: pathValue })) {
			checkPath(pathValue);
		} else {
			pathValue = '';
		}
	});

	const closeGuard = getCurrentWindow().onCloseRequested(event => {
		if (!$hasUnsavedChanges) return;
		event.preventDefault();
		leaveEditor(() => getCurrentWindow().destroy());
	});
	onDestroy(() => {
		isOpen = false;
		closeGuard.then(stop => stop());
	});
</script>

<div id="addon-editor" tabindex="-1" bind:this={page}>
	<header>
		<div id="location">
			<button type="button" id="back" class="btn" on:click={() => leaveEditor()}><Icon svg={ChevronLeftIcon} size="1rem"/>{$_('editor.back')}</button>
			<nav>
				<button type="button" on:click={() => leaveEditor()}>{$_('my_workshop')}</button>
				<span aria-hidden="true">›</span>
				<button type="button" id="addon-name" dir="auto" on:click={() => section = 'details'}>{published?.title ?? $_('editor.new_addon')}</button>
				<span aria-hidden="true">›</span>
				<strong>{sectionNames[section]}</strong>
			</nav>
			{#if published}
				<a class="color" href="https://steamcommunity.com/sharedfiles/filedetails/?id={published.id}" target="_blank">{$_('workshop_page')} <Icon svg={OpenInNewIcon} size=".8rem"/></a>
			{/if}
		</div>
		<div id="sections">
			{#each SECTIONS as name}
				<button type="button" class:active={section === name} aria-current={section === name ? 'page' : undefined} on:click={() => section = name}>
					{sectionNames[name]}
					{#if name === 'files' && pathFailMessage}
						<span class="alert"><Icon svg={ErrorIcon} size="1rem"/></span>
					{:else if editedSections.includes(name)}
						<span class="edited"></span>
					{/if}
				</button>
			{/each}
		</div>
	</header>

	<div id="section" class="hide-scroll" inert={$isPublishing || undefined}>
		<div id="details" hidden={section !== 'details'}>
			<div id="icon">
				<div class="label">{$_('fields.preview')}</div>
				<button type="button" id="icon-container" aria-label={$_('browse')} on:click={browseIcon}>
					{#if canUpscale && upscale}
						<div id="addon-icon" class="upscale">
							<img src={vpkIconBase64} alt=""/>
							<img src={DEFAULT_ICON} alt=""/>
						</div>
					{:else if vpkIconPath}
						<div id="addon-icon"><img src={vpkIconBase64} alt=""/></div>
					{:else if published}
						<div id="addon-icon"><AddonThumbnail src={vpkIconBase64}/></div>
					{:else}
						<div id="addon-icon"><img src={DEFAULT_ICON} alt=""/></div>
					{/if}
				</button>
				<div id="icon-buttons">
					{#if vpkIconPath}
						<button type="button" class="btn" on:click={removeIcon}><Icon svg={CloseIcon} size="1rem"/>{$_('remove_icon')}</button>
					{:else}
						<button type="button" class="btn" on:click={browseIcon}><Icon svg={FolderIcon} size="1rem"/>{$_('browse')}</button>
					{/if}
					{#if published}
						<button type="button" class="btn primary icon-only" aria-label={$_('publish_icon')} on:click={publishIcon} use:tippy={$_('publish_icon')} class:disabled={!vpkIconPath} aria-disabled={!vpkIconPath}><Icon svg={CloudUploadIcon} size="1rem"/></button>
					{/if}
				</div>
				<p>{$_('icon_instructions')}</p>
				<label id="upscale" class:disabled={!canUpscale}>
					<input type="checkbox" bind:checked={upscale} disabled={!canUpscale}/>
					{$_('upscale_addon_icon')}
				</label>
			</div>

			<div id="texts">
				<label class="label" for="addon-title">{$_('fields.title')}</label>
				<input type="text" id="addon-title" dir="auto" maxlength="128" bind:value={title}/>

				<label class="label" for="addon-visibility">{$_('fields.visibility')}</label>
				<select id="addon-visibility" bind:value={visibility}>
					{#each VISIBILITIES as choice}
						<option value={choice}>{$_('visibility.' + choice)}</option>
					{/each}
				</select>

				<div id="description-header">
					<label for="addon-description">{$_('fields.description')}</label>
					<CopyButton text={description}/>
					<button type="button" class="btn" on:click={() => pickingAddon = true}>{$_('editor.use_description')}</button>
				</div>
				<textarea id="addon-description" dir="auto" maxlength="7999" bind:value={description}></textarea>
			</div>

			<div id="tags">
				<div class="label">{$_('fields.tags')}</div>
				<div class="panel">
					{#each TAG_GROUPS as group}
						<fieldset>
							<legend>{$_('tag_groups.' + group.name)}</legend>
							{#each group.tags as tag}
								<label><input type={group.limit === 1 ? 'radio' : 'checkbox'} name={group.name} value={tag} checked={tags.includes(tag)} disabled={group.limit !== 1 && !tags.includes(tag) && isFull(tags, group)} on:change={() => tags = toggleTag(tags, group, tag)}/>{tag}</label>
							{/each}
						</fieldset>
					{/each}
				</div>
			</div>
		</div>

		<div id="images" hidden={section !== 'images'}>
			<ShowcaseImages isLoaded={images !== null} bind:items={showcase} error={imagesError} loadError={imagesLoadError} reload={loadImages}/>
		</div>

		<div id="files" hidden={section !== 'files'}>
			<div id="content">
				<label class="label" for="addon-path">{$_('editor.content', { values: gameValues() })}</label>
				<div id="path-container">
					<input type="text" id="addon-path" dir="ltr" class:error={pathFailMessage} aria-invalid={pathFailMessage !== null} aria-describedby="path-error" on:change={e => changePath(e.target.value.trim())} value={pathValue}/>
					<button type="button" class="btn icon-only" aria-label={$_('browse_folder')} on:click={() => browseAddon({ directory: true })} use:tippy={$_('browse_folder')}><Icon svg={FolderIcon} size="1rem"/></button>
					<button type="button" class="btn icon-only" aria-label={$_('browse_vpk', { values: gameValues() })} on:click={() => browseAddon({ filters: [{ extensions: [format], name: format.toUpperCase() }] })} use:tippy={$_('browse_vpk', { values: gameValues() })}><Icon svg={InsertDriveFileIcon} size="1rem"/></button>
				</div>
				<div id="path-error" role="alert">
					{#if pathFailMessage}<Icon svg={ErrorIcon} size="1rem"/> {pathFailMessage}{/if}
				</div>
				{#if published}
					<label id="send-files" class:disabled={!pathValue}>
						<input type="checkbox" bind:checked={sendFiles} disabled={!pathValue}/>
						{$_('editor.send_files')}
					</label>
				{/if}
				<FileBrowser fileSelect={path => changePath(path)} background={true} browsePath={pathValue || null} entriesList={vpkEntries} {openEntry} open={openAddon} size={vpkSize}/>
			</div>

			<div id="ignored">
				<label class="label" for="add-ignored">{$_('ignored_file_patterns')}</label>
				<input type="text" id="add-ignored" dir="ltr" placeholder={$_('add_ellipsis')} on:keypress={ignoreKeyPress}/>
				<div id="ignore" class="panel" dir="ltr">
					{#each ignoreGlobs as ignore}
						<button type="button" on:click={removeIgnore}>{ignore}</button>
					{/each}
					{#each window.DEFAULT_IGNORE_GLOBS as ignore}
						<div class="default" use:tippyFollow={$_('ignored_for_convenience')}>{ignore}</div>
					{/each}
				</div>
			</div>
		</div>

		<div id="release" hidden={section !== 'release'}>
			{#if published}
				<label class="label" for="addon-changes">{$_('editor.change_notes')}</label>
				<textarea id="addon-changes" dir="auto" maxlength="7999" bind:value={changes}></textarea>
			{/if}
			<div class="label">{$_('editor.what_changes')}</div>
			<dl class="panel">
				{#each [...new Set([...changed, ...missing])] as field}
					<div>
						<dt>{$_('fields.' + field)}</dt>
						<dd>
							{#if missing.includes(field)}
								<span class="alert"><Icon svg={ErrorIcon} size="1rem"/> {$_('editor.needed')}</span>
							{:else}
								{#if published && !['path', 'preview', 'images'].includes(field)}
									<del dir="auto">{fieldText(field, published)}</del>
								{/if}
								<ins dir={field === 'path' || field === 'preview' ? 'ltr' : 'auto'}>{fieldText(field, form)}{field === 'path' ? ` (${filesize(vpkSize)})` : ''}</ins>
							{/if}
						</dd>
					</div>
				{:else}
					<div>{$_('editor.nothing_changed')}</div>
				{/each}
			</dl>
			{#if published}
				<div id="earlier-notes">
					<div class="label">{$_('editor.earlier_notes')}</div>
					<div class="panel">
						{#if earlierNotesError}
							<div class="note alert"><Icon svg={ErrorIcon} size="1rem"/> {earlierNotesError}</div>
						{:else}
							{#each earlierNotes as note}
								<div class="note">
									<div class="note-header">
										<span><Timestamp unix={note.date}/></span>
										<CopyButton text={note.text}/>
										<button type="button" class="btn" on:click={() => changes = addText(changes, note.text)}>{$_('editor.use')}</button>
									</div>
									<div class="note-text select" dir="auto">{note.text}</div>
								</div>
							{:else}
								<div class="note empty">{$_('editor.no_notes')}</div>
							{/each}
						{/if}
					</div>
				</div>
			{/if}
		</div>
	</div>

	<footer>
		<p id="policy-notice">{noticeStart}<button type="button" on:click={() => showingPolicy = true}>{noticeLink}</button>{noticeEnd}</p>
		<div id="summary">
			{#if sendFiles && pathFailMessage}
				<span class="alert"><Icon svg={ErrorIcon} size="1rem"/> {pathFailMessage}</span>
			{:else if missing.length > 0}
				{$_('editor.missing', { values: { fields: fieldNames(missing) } })}
			{:else if !published}
				{$_('editor.ready')}
			{:else if changed.length > 0}
				{$_('editor.will_change', { values: { fields: fieldNames(changed) } })}
				<small>{$_('editor.rest_unchanged')}</small>
			{:else}
				{$_('editor.nothing_changed')}
			{/if}
		</div>
		<button type="button" id="publish" class="btn primary" on:click={publish} class:disabled={!canPublish} aria-disabled={!canPublish}>
			{#if $isPublishing}
				<Loading size="1.1rem"/>
			{:else}
				<Icon svg={CloudUploadIcon} size="1.1rem"/>{$_(published ? 'update_exclamation' : 'publish_exclamation')}
			{/if}
		</button>
	</footer>
</div>

<AddonPicker active={pickingAddon} pick={useDescriptionOf} cancel={() => pickingAddon = false}/>

<PolicyDialog active={showingPolicy} close={() => showingPolicy = false}/>

<style>
	#addon-editor {
		height: 100%;
		display: flex;
		flex-direction: column;
		outline: none;
	}

	header {
		padding: var(--space-3) var(--space-5) 0;
		border-bottom: 1px solid var(--border);
	}
	#location {
		display: flex;
		align-items: center;
		gap: var(--space-3);
	}
	#location > nav {
		flex: 1;
		min-width: 0;
		display: flex;
		align-items: center;
		gap: var(--space-2);
		white-space: nowrap;
		color: var(--text-muted);
	}
	#location > nav > button {
		color: var(--text-secondary);
	}
	#location > nav > button:hover {
		color: var(--text);
		text-decoration: underline;
		text-underline-offset: 5px;
	}
	#location #addon-name {
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	#location strong {
		color: var(--text);
		font-weight: 600;
	}
	#location > a {
		white-space: nowrap;
	}
	:global([dir='rtl']) #back > :global(svg) {
		transform: scaleX(-1);
	}

	#sections {
		display: flex;
		gap: var(--space-1);
		margin-top: var(--space-2);
	}
	#sections > button {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		min-height: 34px;
		padding: var(--space-2) var(--space-4);
		border-bottom: 2px solid transparent;
		color: var(--text-secondary);
	}
	#sections > button:hover {
		color: var(--text);
	}
	#sections > button.active {
		border-color: var(--accent);
		color: var(--text);
		font-weight: 600;
	}
	#sections > button:focus-visible {
		outline-offset: -2px;
	}
	.edited {
		width: 7px;
		height: 7px;
		border-radius: 50%;
		background-color: var(--accent);
	}
	.alert, #path-error {
		color: var(--status-danger-text);
	}

	#section {
		flex: 1;
		min-height: 0;
	}
	#section[inert] {
		opacity: .5;
	}
	#section > div {
		display: flex;
		gap: var(--space-5);
		min-height: 100%;
		padding: var(--space-5);
	}
	#section > [hidden] {
		display: none;
	}
	.label {
		display: block;
		margin-bottom: var(--space-2);
		font-weight: 600;
	}

	#icon {
		flex: none;
		width: 12rem;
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
	#icon-buttons {
		display: flex;
		gap: var(--space-2);
		margin-top: var(--space-2);
	}
	#icon-buttons > .btn:not(.icon-only) {
		flex: 1;
	}
	#addon-icon {
		width: 100%;
		height: 12rem;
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

	#icon > p {
		white-space: pre-line;
		line-height: 1.5;
		font-size: .85em;
		color: var(--text-secondary);
	}
	#upscale, #send-files {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		font-size: .9em;
		cursor: pointer;
	}
	#upscale.disabled, #send-files.disabled {
		color: var(--text-muted);
		cursor: default;
	}
	#upscale > input, #send-files > input {
		margin: 0;
	}
	#send-files {
		margin-bottom: var(--space-3);
	}

	#texts {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
	}
	#texts > input, #texts > select {
		margin-bottom: var(--space-4);
	}
	textarea {
		resize: none;
		line-height: 1.5;
	}
	#description-header {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: flex-end;
		gap: var(--space-2);
		margin-bottom: var(--space-2);
	}
	#description-header > label {
		flex: 1;
		font-weight: 600;
	}
	#addon-description {
		flex: 1;
		min-height: 12rem;
	}

	#tags {
		flex: none;
		width: 14rem;
		display: flex;
		flex-direction: column;
	}
	#tags > .panel {
		flex: 1 0 20rem;
		height: 0;
		overflow: auto;
		padding: var(--space-3);
	}
	#tags fieldset {
		border: none;
		padding: 0;
		margin: 0 0 var(--space-3) 0;
		break-inside: avoid;
	}
	#tags legend {
		color: var(--accent);
		font-size: .8em;
		font-weight: 600;
		margin-bottom: var(--space-1);
	}
	#tags fieldset label {
		display: flex;
		align-items: center;
		padding: 3px 0;
		font-size: .9em;
		cursor: pointer;
	}
	#tags fieldset label:hover {
		color: var(--accent-hover);
	}
	#tags fieldset label:has(:disabled) {
		color: var(--text-muted);
		cursor: default;
	}
	#tags input {
		margin: 0;
		margin-inline-end: var(--space-2);
	}

	#content {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
	}
	#path-container {
		display: flex;
		gap: var(--space-2);
	}
	#path-container > input {
		flex: 1;
		width: 0;
		font-family: var(--font-mono);
	}
	#path-error {
		margin: var(--space-2) 0;
		font-size: .9em;
	}
	#content > :global(#file-browser) {
		min-height: 14rem;
		border: 1px solid var(--border);
		border-radius: var(--radius-md);
		overflow: hidden;
	}
	#ignored {
		flex: none;
		width: 14rem;
		display: flex;
		flex-direction: column;
	}
	#ignore {
		flex: 1 0 10rem;
		height: 0;
		margin-top: var(--space-2);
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

	#section > #release:not([hidden]), #section > #images:not([hidden]) {
		display: block;
	}
	#addon-changes {
		height: 9rem;
		margin-bottom: var(--space-5);
	}
	dl {
		margin: 0;
	}
	dl > div {
		display: flex;
		gap: var(--space-4);
		padding: var(--space-3);
	}
	dl > div:not(:last-child) {
		border-bottom: 1px solid var(--border);
	}
	dt {
		flex: none;
		width: 7rem;
		color: var(--text-secondary);
	}
	dd {
		flex: 1;
		min-width: 0;
		margin: 0;
	}
	dd > del, dd > ins {
		display: block;
		max-height: 10rem;
		overflow: auto;
		white-space: pre-wrap;
		overflow-wrap: anywhere;
		text-decoration: none;
	}
	dd > del {
		margin-bottom: var(--space-1);
		color: var(--text-muted);
		text-decoration: line-through;
	}

	#earlier-notes {
		margin-top: var(--space-5);
	}
	.note {
		padding: var(--space-3);
	}
	.note:not(:last-child) {
		border-bottom: 1px solid var(--border);
	}
	.note.empty {
		color: var(--text-secondary);
	}
	.note-header {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}
	.note-header > span {
		flex: 1;
		color: var(--text-secondary);
	}
	.note-text {
		max-height: 10rem;
		margin-top: var(--space-2);
		overflow: auto;
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}

	footer {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2) var(--space-4);
		padding: var(--space-3) var(--space-5);
		background-color: var(--bg-sidebar);
		border-top: 1px solid var(--border);
	}
	#policy-notice {
		flex: 0 0 100%;
		margin: 0;
		font-size: .8em;
		line-height: 1.4;
		color: var(--text-secondary);
	}
	#policy-notice > button {
		display: inline;
		color: var(--accent);
		text-decoration: underline;
		text-underline-offset: 3px;
	}
	#policy-notice > button:hover {
		color: var(--accent-hover);
	}
	#summary {
		flex: 1;
		min-width: 0;
	}
	#summary > small {
		display: block;
		margin-top: 2px;
		color: var(--text-secondary);
	}
	#publish {
		min-width: 7rem;
	}

	@media (max-width: 1000px) {
		#section > #details:not([hidden]) {
			flex-wrap: wrap;
		}
		#description-header {
			justify-content: flex-start;
		}
		#description-header > label {
			flex-basis: 100%;
		}
		#description-header > :global(.btn) {
			padding-inline: var(--space-3);
		}
		#tags {
			width: 100%;
		}
		#tags > .panel {
			flex: none;
			height: auto;
			columns: 3;
		}
		#ignored {
			width: 11rem;
		}
	}
</style>
