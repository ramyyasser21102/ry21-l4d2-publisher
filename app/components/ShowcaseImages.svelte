<script>
	import { _ } from 'svelte-i18n';
	import { CircleAlert, Plus, Video } from 'akar-icons-svelte';
	import * as dialog from '@tauri-apps/plugin-dialog';
	import { invoke } from '@tauri-apps/api/core';
	import { playSound } from '../sounds';
	import Loading from './Loading.svelte';

	export let images;
	export let changes;
	export let error;
	export let loadError;
	export let reload;

	let invalidFiles = [];

	async function choose(multiple) {
		const chosen = await dialog.open({
			multiple,
			filters: [{ extensions: ['jpg', 'jpeg', 'png', 'gif'], name: $_('fields.images') }],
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

	async function add() {
		const added = await choose(true);
		changes = { ...changes, added: [...changes.added, ...added] };
	}

	async function replace(key) {
		const [image] = await choose(false);
		if (image) changes = { ...changes, replaced: { ...changes.replaced, [key]: image } };
	}

	function remove(key) {
		changes = { ...changes, removed: [...changes.removed, key] };
	}

	function undo(key) {
		const { [key]: _undone, ...replaced } = changes.replaced;
		changes = { ...changes, replaced, removed: changes.removed.filter(removed => removed !== key) };
	}

	function undoAdded(image) {
		changes = { ...changes, added: changes.added.filter(added => added !== image) };
	}
</script>

<div id="showcase-images">
	<div id="heading">
		<h3>{$_('fields.images')}</h3>
		<button type="button" class="btn" on:click={add}><Plus size="1rem"/>{$_('editor.add_images')}</button>
	</div>

	<div role="alert">
		{#if error}
			<p class="alert"><CircleAlert size="1rem"/> {$_('editor.images_failed', { values: { error } })}</p>
		{/if}
		{#each invalidFiles as name}
			<p class="alert"><CircleAlert size="1rem"/> {$_('editor.image_invalid', { values: { name } })}</p>
		{/each}
		{#if loadError}
			<p class="alert"><CircleAlert size="1rem"/> {loadError} <button type="button" class="btn" on:click={reload}>{$_('editor.try_again')}</button></p>
		{/if}
	</div>

	<div id="image-list">
		{#each images ?? [] as image (image.index)}
			{@const isRemoved = changes.removed.includes(image.key)}
			{@const replacement = changes.replaced[image.key]}
			<div class="panel image" class:changed={replacement} class:removed={isRemoved}>
				{#if image.is_image}
					<img src={replacement?.preview ?? image.url} alt={image.name}/>
				{:else}
					<div class="video"><Video size="3rem"/></div>
				{/if}
				<div class="caption">
					{#if isRemoved || replacement}
						<span>{$_(isRemoved ? 'editor.will_remove' : 'editor.will_replace')}</span>
						<button type="button" class="btn" on:click={() => undo(image.key)}>{$_('editor.undo')}</button>
					{:else if image.is_image}
						<button type="button" class="btn" on:click={() => replace(image.key)}>{$_('editor.replace')}</button>
						<button type="button" class="btn" on:click={() => remove(image.key)}>{$_('editor.remove')}</button>
					{:else}
						<span>{$_('editor.video')}</span>
					{/if}
				</div>
			</div>
		{/each}
		{#each changes.added as image}
			<div class="panel image changed">
				<img src={image.preview} alt={image.name}/>
				<div class="caption">
					<span>{$_('editor.new_image')}</span>
					<button type="button" class="btn" on:click={() => undoAdded(image)}>{$_('editor.undo')}</button>
				</div>
			</div>
		{/each}
	</div>

	{#if images === null && !loadError}
		<div id="loading"><Loading size="2rem"/></div>
	{:else if images?.length === 0 && changes.added.length === 0}
		<p>{$_('editor.no_images')}</p>
	{/if}
	<p>{$_('editor.images_hint')}</p>
</div>

<style>
	#heading {
		display: flex;
		align-items: center;
		justify-content: space-between;
		margin-bottom: var(--space-4);
	}
	h3 {
		margin: 0;
		font-size: 1em;
	}
	#image-list {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(15rem, 1fr));
		gap: var(--space-3);
	}
	.image {
		overflow: hidden;
	}
	.image.changed {
		border-color: var(--accent);
	}
	.image.removed {
		border-color: var(--status-danger-text);
	}
	.image > img, .video {
		display: block;
		width: 100%;
		aspect-ratio: 16 / 9;
		object-fit: contain;
		background-color: var(--bg);
	}
	.video {
		display: flex;
		align-items: center;
		justify-content: center;
		color: var(--text-muted);
	}
	.image.removed > img {
		opacity: .3;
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
