<script>
	import { _ } from 'svelte-i18n';
	import Icon from './Icon.svelte';
	import { AddIcon, ChevronLeftIcon, ChevronRightIcon, ErrorIcon, VideocamIcon } from '../icons.js';
	import * as dialog from '@tauri-apps/plugin-dialog';
	import { invoke } from '@tauri-apps/api/core';
	import { tick } from 'svelte';
	import { playSound } from '../sounds';
	import { tippy } from '../tippy.js';
	import { moveItem, newItem, videoId } from '../showcase-images';
	import Loading from './Loading.svelte';

	export let isLoaded;
	export let items;
	export let error;
	export let loadError;
	export let reload;

	let invalidFiles = [];
	let newLink = '';
	let isLinkInvalid = false;
	let replacingVideo = null;
	let replacementLink = '';

	$: canMove = items.every(({ kind }) => kind !== 'other');
	$: sections = [
		{ id: 'video-list', title: $_('editor.videos'), empty: $_('editor.no_videos'), hint: $_('editor.order_hint'), items: items.filter(({ kind }) => kind !== 'image') },
		{ id: 'image-list', title: $_('editor.images'), empty: $_('editor.no_images'), hint: $_('editor.images_hint'), items: items.filter(({ kind }) => kind === 'image') },
	];

	const thumbnail = id => `https://i.ytimg.com/vi/${id}/mqdefault.jpg`;

	async function choose(multiple) {
		const chosen = await dialog.open({
			multiple,
			filters: [{ extensions: ['jpg', 'jpeg', 'png', 'gif'], name: $_('editor.images') }],
		});
		invalidFiles = [];
		const valid = [];
		for (const path of [chosen ?? []].flat()) {
			const name = path.split(/[\\/]/).pop();
			try {
				valid.push({ path, name, preview: await invoke('verify_image', { path }) });
			} catch {
				invalidFiles = [...invalidFiles, name];
			}
		}
		if (invalidFiles.length > 0) playSound('error');
		return valid;
	}

	function change(key, marks) {
		items = items.map(item => item.key === key ? { ...item, ...marks } : item);
	}

	async function addImages() {
		const added = await choose(true);
		items = [...items, ...added.map(content => newItem('image', content))];
	}

	async function replace({ key, kind }) {
		if (kind === 'video') {
			replacingVideo = key;
			replacementLink = '';
			await tick();
			document.getElementById('replacement-link')?.focus();
			return;
		}
		const [content] = await choose(false);
		if (content) change(key, { content });
	}

	function readLink(link) {
		const video = videoId(link);
		isLinkInvalid = video === null;
		if (isLinkInvalid) playSound('error');
		return video;
	}

	function addVideo() {
		const video = readLink(newLink);
		if (!video) return;
		items = [...items, newItem('video', { video })];
		newLink = '';
	}

	function replaceVideo() {
		const video = readLink(replacementLink);
		if (!video) return;
		change(replacingVideo, { content: { video } });
		replacingVideo = null;
	}

	function stopReplacing() {
		replacingVideo = null;
		isLinkInvalid = false;
	}

	function undo({ key, index }) {
		if (index === undefined) items = items.filter(item => item.key !== key);
		else change(key, { removed: undefined, content: undefined });
	}

	async function move({ key }, step, button) {
		items = moveItem(items, key, step);
		await tick();
		button.focus();
	}

	const status = ({ index, removed, content }) => {
		if (removed) return 'will_remove';
		if (index === undefined) return 'new_image';
		return content ? 'will_replace' : null;
	};
</script>

<div id="showcase-images">
	<div role="alert">
		{#if error}
			<p class="alert"><Icon svg={ErrorIcon} size="1rem"/> {$_('editor.images_failed', { values: { data: error } })}</p>
		{/if}
		{#each invalidFiles as name}
			<p class="alert"><Icon svg={ErrorIcon} size="1rem"/> {$_('editor.image_invalid', { values: { name } })}</p>
		{/each}
		{#if isLinkInvalid}
			<p class="alert"><Icon svg={ErrorIcon} size="1rem"/> {$_('editor.video_invalid')}</p>
		{/if}
		{#if loadError}
			<p class="alert"><Icon svg={ErrorIcon} size="1rem"/> {loadError} <button type="button" class="btn" on:click={reload}>{$_('editor.try_again')}</button></p>
		{/if}
	</div>

	{#if !isLoaded && !loadError}
		<div id="loading"><Loading size="2rem"/></div>
	{/if}

	{#each sections as section (section.id)}
		{@const remaining = section.items.filter(({ removed }) => !removed)}
		<section>
			<div class="heading">
				<h3>{section.title}</h3>
				{#if section.id === 'image-list'}
					<button type="button" id="add-images" class="btn" on:click={addImages}><Icon svg={AddIcon} size="1rem"/>{$_('editor.add_images')}</button>
				{:else}
					<form on:submit|preventDefault={addVideo}>
						<input type="text" id="new-video" dir="ltr" class:error={isLinkInvalid && replacingVideo === null} aria-label={$_('editor.video_link')} placeholder="https://www.youtube.com/watch?v=" bind:value={newLink}/>
						<button type="submit" class="btn"><Icon svg={AddIcon} size="1rem"/>{$_('editor.add_video')}</button>
					</form>
				{/if}
			</div>

			<div id={section.id} class="cards">
				{#each section.items as item (item.key)}
					{@const mark = status(item)}
					{@const position = remaining.indexOf(item)}
					<div class="panel image" class:changed={item.content && !item.removed} class:removed={item.removed}>
						{#if item.kind === 'image'}
							<img src={item.content?.preview ?? item.url} alt={item.content?.name ?? item.name}/>
						{:else if item.kind === 'video'}
							<img src={thumbnail(item.content?.video ?? item.url)} alt={item.content?.video ?? item.url} referrerpolicy="no-referrer"/>
						{:else}
							<div class="other"><Icon svg={VideocamIcon} size="3rem"/></div>
						{/if}
						{#if !item.removed}
							<div class="order panel">
								{#if canMove && remaining.length > 1}
									<button type="button" aria-label={$_('editor.move_earlier')} aria-disabled={position === 0} use:tippy={$_('editor.move_earlier')} on:click={event => move(item, -1, event.currentTarget)}><Icon svg={ChevronLeftIcon} size="1rem"/></button>
								{/if}
								<span>{position + 1}</span>
								{#if canMove && remaining.length > 1}
									<button type="button" aria-label={$_('editor.move_later')} aria-disabled={position === remaining.length - 1} use:tippy={$_('editor.move_later')} on:click={event => move(item, 1, event.currentTarget)}><Icon svg={ChevronRightIcon} size="1rem"/></button>
								{/if}
							</div>
						{/if}
						<div class="caption">
							{#if replacingVideo === item.key}
								<form on:submit|preventDefault={replaceVideo}>
									<input type="text" id="replacement-link" dir="ltr" class:error={isLinkInvalid} aria-label={$_('editor.video_link')} placeholder="https://www.youtube.com/watch?v=" bind:value={replacementLink}/>
									<button type="submit" class="btn">{$_('editor.replace')}</button>
									<button type="button" class="btn" on:click={stopReplacing}>{$_('editor.undo')}</button>
								</form>
							{:else if mark}
								<span>{$_('editor.' + mark)}</span>
								<button type="button" class="btn" on:click={() => undo(item)}>{$_('editor.undo')}</button>
							{:else if item.kind === 'other'}
								<span>{$_('editor.video')}</span>
							{:else}
								<button type="button" class="btn" on:click={() => replace(item)}>{$_('editor.replace')}</button>
								<button type="button" class="btn" on:click={() => change(item.key, { removed: true })}>{$_('editor.remove')}</button>
							{/if}
						</div>
					</div>
				{/each}
			</div>

			{#if isLoaded && section.items.length === 0}
				<p>{section.empty}</p>
			{/if}
			<p>{section.hint}</p>
		</section>
	{/each}
</div>

<style>
	section {
		margin-bottom: var(--space-6);
	}
	.heading {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		margin-bottom: var(--space-4);
	}
	h3 {
		margin: 0;
		font-size: 1em;
	}
	form {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--space-2);
	}
	.heading form {
		flex: 0 1 30rem;
	}
	form > input {
		flex: 1 1 10rem;
		min-width: 0;
	}
	.cards {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(15rem, 1fr));
		gap: var(--space-3);
	}
	.image {
		position: relative;
		overflow: hidden;
	}
	.image.changed {
		border-color: var(--accent);
	}
	.image.removed {
		border-color: var(--status-danger-text);
	}
	.image > img, .other {
		display: block;
		width: 100%;
		aspect-ratio: 16 / 9;
		object-fit: contain;
		background-color: var(--bg);
	}
	.other {
		display: flex;
		align-items: center;
		justify-content: center;
		color: var(--text-muted);
	}
	.image.removed > img {
		opacity: .3;
	}
	.order {
		position: absolute;
		top: var(--space-2);
		inset-inline-start: var(--space-2);
		display: flex;
		align-items: center;
	}
	.order > span {
		min-width: 1.75rem;
		text-align: center;
		font-weight: 600;
	}
	.order > button {
		display: flex;
		padding: var(--space-2);
	}
	.order > button:hover {
		background: var(--surface-hover);
	}
	.order > button[aria-disabled='true'] {
		background: none;
		color: var(--text-disabled);
		cursor: default;
	}
	:global([dir='rtl']) .order > button > :global(svg) {
		transform: scaleX(-1);
	}
	.caption {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: flex-end;
		gap: var(--space-2);
		min-height: 3.5rem;
		padding: var(--space-2) var(--space-3);
	}
	.caption > span {
		flex: 1;
	}
	.changed .caption > span {
		color: var(--accent);
	}
	.removed .caption > span, .alert {
		color: var(--status-danger-text);
	}
	#loading {
		position: relative;
		height: 8rem;
	}
	p {
		margin: var(--space-3) 0;
		line-height: 1.5;
		color: var(--text-secondary);
	}
	p.alert {
		color: var(--status-danger-text);
	}
</style>
