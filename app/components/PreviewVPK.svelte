<script>
	import { Steam } from '../steam.js';
	import { _ } from 'svelte-i18n';
	import filesize from 'filesize';
	import Dead from './Dead.svelte';
	import SteamID from 'steamid';
	import { LinkOut } from 'akar-icons-svelte';
	import { invoke } from '@tauri-apps/api/core';
	import Timestamp from './Timestamp.svelte';
	import { onDestroy } from 'svelte';
	import { Transaction } from '../transactions.js';
	import Loading from './Loading.svelte';
	import Modal from './Modal.svelte';
	import Addon from './Addon.svelte';
	import FileBrowser from './FileBrowser.svelte';
	import DestinationSelect from './DestinationSelect.svelte';
	import { writable } from 'svelte/store';

	export let active = false;
	export let promises;
	export let cancel;

	let subscriptions = [];
	onDestroy(() => subscriptions.forEach(subscription => subscription()));

	let vpkSize;
	let vpkPath;
	let entriesList = writable([]);

	function extractEntry(entryPath) {
		if (!vpkPath) return;
		invoke('extract_preview_entry', { vpkPath, entryPath })
			.then(transactionId => new Transaction(transactionId, transaction => {
				return $_('extracting_progress', { values: {
					pct: transaction.progress,
					data: filesize((transaction.progress / 100) * vpkSize),
					dataTotal: filesize(vpkSize)
				}});
			}));
	}

	function extractVPK(dest) {
		destinationSelect = false;

		if (!vpkPath) return;
		invoke('extract_preview_vpk', { vpkPath, dest })
			.then(transactionId => new Transaction(transactionId, transaction => {
				return $_('extracting_progress', { values: {
					pct: transaction.progress,
					data: filesize((transaction.progress / 100) * vpkSize),
					dataTotal: filesize(vpkSize)
				}});
			}));
	}

	let destinationSelect = false;
	function chooseDestination() {
		destinationSelect = true;
	}

	let addon = new Promise(() => {});
	async function updateEntries(workshop, vpk) {
		vpkPath = vpk?.path ?? workshop?.localFile ?? null;
		vpkSize = vpk?.size ?? workshop?.size ?? 0;
		if (vpkPath) {
			const path = vpkPath;
			const entries = await invoke('preview_vpk', { path });
			if (path === vpkPath) $entriesList = entries;
		}
	}
	function updatePromises(latest) {
		const [workshop, vpk] = latest;
		addon = new Promise(() => {});
		vpkPath = null;
		$entriesList = [];

		let workshopData = null;
		let vpkData = null;

		workshop?.then(data => {
			if (latest !== $promises) return data;
			workshopData = data;
			addon = Promise.resolve([workshopData, vpkData]);
			updateEntries(workshopData, vpkData);
			return data;
		});

		vpk?.then(data => {
			if (latest !== $promises) return data;
			vpkData = data;
			addon = Promise.resolve([workshopData, vpkData]);
			updateEntries(workshopData, vpkData);
			return data;
		});
	}
	updatePromises($promises);
	onDestroy(promises.subscribe(updatePromises));

	function open() {
		invoke('open_file_location', { path: vpkPath });
	}

	async function interceptCancel() {
		await invoke('preview_vpk', { path: null });
		destinationSelect = false;
		cancel();
	}
</script>

<Modal id="vpk-preview" {active} cancel={interceptCancel}>
	{#await addon}
		<Loading size="2rem"/>
	{:then [workshop, vpk]}
		{#if !workshop && !vpk}
			<Dead size="2rem"/>
		{:else}
			<div id="content">
				<div id="sidebar">
					<button type="button" class="btn primary extract" on:click={chooseDestination}>{$_('extract')}</button>
					<div id="addon" class="hide-scroll">
						<div><Addon previewing={true} workshopData={$promises[0]} installedData={$promises[1]} fallbackName={vpk ? (vpk.title ?? vpk.extractedName) : null}/></div>
						<div id="tags">
							{#each workshop?.tags ?? (vpk?.type ? [vpk.type] : []) as tag}
								<div class="tag">{tag}</div>
							{/each}
						</div>
						<table id="addon-info">
							<tbody>
								{#if vpk && vpk.size > 0}
									<tr>
										<th>{$_('size')}</th>
										<td class="mono"><bdi dir="ltr">{filesize(vpk.size)}</bdi></td>
									</tr>
								{:else if workshop && workshop.size > 0}
									<tr>
										<th>{$_('size')}</th>
										<td class="mono"><bdi dir="ltr">{filesize(workshop.size)}</bdi></td>
									</tr>
								{/if}
								{#if workshop}
									{#if workshop.owner}
										<tr>
											<th>{$_('author')}</th>
											<td>
												<a target="_blank" class="nostyle" href="https://steamcommunity.com/profiles/{workshop.owner.steamid64}">
													<img id="avatar" src="data:image/png;base64,{workshop.owner.avatar}"/>
													<bdi>{workshop.owner.name}</bdi>
												</a>
											</td>
										</tr>
									{:else if workshop.steamid64}
										<tr>
											<th>{$_('author')}</th>
											<td>
												{#await Steam.getSteamUser(workshop.steamid64)}
													<div id="author-loading">
														<a target="_blank" class="nostyle" href="https://steamcommunity.com/profiles/{workshop.steamid64}">
															<img id="avatar" src="/img/steam_anonymous.jpg"/>
															{new SteamID(workshop.steamid64).getSteam2RenderedID(true)}
														</a>
													</div>
												{:then owner}
													<a target="_blank" class="nostyle" href="https://steamcommunity.com/profiles/{workshop.steamid64}">
														<img id="avatar" src="data:image/png;base64,{owner.avatar}"/>
														<bdi>{owner.name}</bdi>
													</a>
												{:catch}
													<div id="author-loading">
														<a target="_blank" class="nostyle" href="https://steamcommunity.com/profiles/{workshop.steamid64}">
															<img id="avatar" src="/img/steam_anonymous.jpg"/>
															{new SteamID(workshop.steamid64).getSteam2RenderedID(true)}
														</a>
													</div>
													&nbsp;<Dead inline="true"/>
												{/await}
											</td>
										</tr>
									{/if}
									{#if workshop.timeCreated}
										<tr>
											<th>{$_('created')}</th>
											<td><Timestamp unix={workshop.timeCreated}/></td>
										</tr>
									{/if}
									{#if workshop.timeUpdated && workshop.timeUpdated != workshop.timeCreated}
										<tr>
											<th>{$_('updated')}</th>
											<td><Timestamp unix={workshop.timeUpdated}/></td>
										</tr>
									{/if}
								{/if}
							</tbody>
						</table>
						{#if (vpk && vpk.id) || workshop}
							<div id="ws-link"><a class="color" href="https://steamcommunity.com/sharedfiles/filedetails/?id={vpk?.id ?? workshop.id}" target="_blank">{$_('steam_workshop')}<LinkOut size=".8rem"/></a></div>
						{/if}
						{#if workshop && workshop.description}
							<p id="description" class="select" dir="auto">{workshop.description}</p>
						{/if}
					</div>
				</div>

				{#if vpk || workshop.localFile}
					<FileBrowser browsePath={vpkPath} {entriesList} {open} openEntry={extractEntry} size={vpkSize}/>
				{:else}
					<Dead size="2rem"/>
				{/if}
			</div>

			<DestinationSelect active={destinationSelect} cancel={() => destinationSelect = false} callback={extractVPK} text={$_('extract')} extractedName={vpk?.extractedName} />
		{/if}
	{/await}
</Modal>

<style>
	:global(#vpk-preview > .hide-scroll) {
		max-width: 100%;
		max-height: 100%;
		width: 63rem;
		height: 44rem;
	}
	@media (max-width: 63rem), (max-height: 44rem) {
		:global(#vpk-preview > .hide-scroll) {
			width: 100%;
			height: 100%;
		}
	}
	:global(#vpk-preview) #content {
		display: flex;
		height: 100%;
	}
	:global(#vpk-preview > div > .dead), :global(#vpk-preview > div > .loading) {
		position: absolute;
	}

	:global(#vpk-preview) #sidebar {
		display: flex;
		flex-direction: column;
		overflow: hidden;
		background-color: var(--bg-sidebar);
		border-inline-end: 1px solid var(--border);
	}
	.extract {
		margin: var(--space-4) var(--space-4) 0;
	}
	#addon {
		width: 17rem;
		padding: var(--space-4);
		flex: 1;
	}

	#addon #tags {
		line-height: 1.7rem;
		margin-top: var(--space-3);
	}
	#addon-info {
		text-align: start;
		font-size: .9em;
		border-spacing: var(--space-2);
		margin: var(--space-2) calc(-1 * var(--space-2));
	}
	#addon-info th {
		text-align: start;
		color: var(--text-secondary);
		font-weight: 500;
	}

	#addon #description {
		margin: 0;
		margin-top: var(--space-3);
		white-space: pre-line;
		line-height: 1.5;
		color: var(--text-secondary);
	}

	#addon #avatar, #addon #avatar + bdi {
		vertical-align: middle;
	}
	#addon #avatar {
		width: 1.5rem;
		border-radius: var(--radius-sm);
		margin-inline-end: var(--space-1);
	}

	#ws-link {
		margin-top: var(--space-3);
		margin-bottom: var(--space-3);
	}
	#ws-link :global(.icon) {
		margin-inline-start: .2rem;
	}

	#author-loading {
		display: flex;
		width: 100%;
	}
	:global([dir='rtl']) #author-loading > a {
		white-space: normal;
	}
	#author-loading > a {
		flex: 1;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
</style>
