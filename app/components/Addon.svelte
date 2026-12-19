<script>
	import { _ } from 'svelte-i18n';
	import { CirclePlus } from 'akar-icons-svelte';
	import { Steam } from '../steam';
	import Loading from './Loading.svelte';
	import AddonThumbnail from './AddonThumbnail.svelte';
	import AddonStats from './AddonStats.svelte';
	import { clickOnEnter } from '../keyboard';
	import { registerContext } from './ContextMenu.svelte';
	import { onMount } from 'svelte';

	// TODO merge workshop and vpk promises?

	export let newAddon = false;
	export let workshopData = null;
	export let installedData = null;
	export let onClick = null;
	export let previewing = false;
	export let fallbackName = null;

	let workshop = workshopData;
	let installed = installedData;

	if (!newAddon) {
		if (!installed && workshop) {
			if (workshop.localFile) {
				installed = Steam.getAddon(workshop.localFile);
			} else {
				installed = Promise.reject().catch(() => {});
			}
		} else if (installed && !workshop) {
			workshop = new Promise((resolve, reject) => {
				installed.then(installed => {
					if (installed.id) {
						Steam.getWorkshopAddon(installed.id).then(item => {
							item.dead ? reject() : resolve(item);
							return item;
						});
					} else {
						reject();
					}
					return installed;
				}, reject);
			});
		}

		if (!workshop && !installed) {
			throw new Error("workshop && installed == null");
		}
	}

	let addonElement;
	if (!newAddon && !previewing) {
		onMount(() => {
			registerContext(addonElement, workshop, installed, !!installedData);
		});
	}

	let addonPreviewLoading = true;
	function addonPreviewLoaded() {
		addonPreviewLoading = false;
	}
</script>

<main class="addon" class:previewing={previewing} tabindex={previewing ? undefined : 0} role={previewing ? undefined : 'button'} on:keydown={previewing ? undefined : clickOnEnter} on:click={e => onClick(e, workshop, installed)} bind:this={addonElement}>
	<div id="card">
		<div id="stats">
			{#if newAddon}
				<AddonStats/>
			{:else}
				{#await workshop}
					<AddonStats/>
				{:then workshop}
					<AddonStats subscriptions={workshop.subscriptions} score={workshop.score ?? 0}/>
				{:catch}
					<AddonStats/>
				{/await}
			{/if}
		</div>

		{#if newAddon}
			<div id="preview" class="new">
				<CirclePlus size="4rem"/>
			</div>
			<div id="title">{$_('publish_new')}</div>
		{:else}
			{#await workshop}
				<div id="preview" class="loading"><Loading size="2rem"/></div>
			{:then workshop}
				<div id="preview" class:loading={addonPreviewLoading}>
					<Loading size="2rem"/>
					<AddonThumbnail src={workshop.previewUrl} on:load={addonPreviewLoaded}/>
				</div>
			{:catch}
				<div id="preview"><AddonThumbnail/></div>
			{/await}

			{#await workshop}
				{#await installed}
					<div id="title" class="select"><bdi class="select">{fallbackName ?? '¯\\_(ツ)_/¯'}</bdi></div>
				{:then installed}
					<div id="title" class="select"><bdi class="select">{installed.title ?? installed.extractedName}</bdi></div>
				{:catch}
					<div id="title" class="select"><bdi class="select">{fallbackName ?? '¯\\_(ツ)_/¯'}</bdi></div>
				{/await}
			{:then workshop}
				<div id="title" class="select"><bdi class="select">{workshop.title}</bdi></div>
			{:catch}
				{#await installed}
					<div id="title" class="select"><bdi class="select">{fallbackName ?? '¯\\_(ツ)_/¯'}</bdi></div>
				{:then installed}
					<div id="title" class="select"><bdi class="select">{installed.title ?? installed.extractedName}</bdi></div>
				{:catch}
					<div id="title" class="select"><bdi class="select">{fallbackName ?? '¯\\_(ツ)_/¯'}</bdi></div>
				{/await}
			{/await}
		{/if}
	</div>
</main>

<style>
	main {
		display: flex;
		flex-direction: column;
		height: 100%;
	}
	main #card {
		flex: 1;
		display: flex;
		flex-direction: column;
	}
	main:not(.previewing) #card {
		padding: var(--space-3);
		background-color: var(--surface);
		border: 1px solid var(--border);
		border-radius: var(--radius-md);
		transition: background-color .1s, border-color .1s;
	}
	main:not(.previewing) {
		cursor: pointer;
	}
	main:not(.previewing):hover #card {
		background-color: var(--surface-hover);
		border-color: var(--accent);
	}
	main:not(.previewing):active #card {
		background-color: var(--bg-sidebar);
	}
	main #title {
		order: 2;
		flex: 1;
		margin-top: var(--space-3);
		font-weight: 600;
		line-height: 1.35;
		overflow-wrap: anywhere;
	}
	main #stats {
		order: 3;
		margin-top: var(--space-2);
	}
	main #preview {
		position: relative;
		order: 1;
		width: 100%;
		aspect-ratio: 1;
	}
	main #preview.loading > :global(.thumbnail) {
		opacity: 0;
	}
	main #preview:not(.loading):not(.new) > :global(.loading) {
		display: none;
	}
	main #preview.loading > :global(.loading), main #preview.new :global(svg) {
		position: absolute;
		margin: auto;
		inset: 0;
		color: var(--text-muted);
	}
	main #preview.new {
		border: 1px dashed var(--border-strong);
		border-radius: var(--radius-sm);
	}
	main:hover #preview.new :global(svg) {
		color: var(--accent);
	}
</style>
