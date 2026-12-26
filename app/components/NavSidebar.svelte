<script context="module">

	const pagesManifest = [
		{
			name: 'my_workshop',
			component: MyWorkshop,
			background: true,
		},
		{
			name: 'installed_addons',
			component: InstalledAddons,
			needsInstalledAddons: true,
		},
		{
			name: 'downloader',
			component: Downloader,
			background: true,
			jobs: downloaderJobs
		},
		{
			name: 'size_analyzer',
			component: AddonSizeAnalyzer,
			needsInstalledAddons: true,
		},
	];

	export const pages = writable(pagesManifest);

</script>

<script>
	import { writable } from 'svelte/store';
	import { _ } from 'svelte-i18n';
	import Sidebar from './Sidebar.svelte';

	import AddonSizeAnalyzer from '../pages/AddonSizeAnalyzer.svelte';
	import Downloader, { downloaderJobs } from '../pages/Downloader.svelte';
	import InstalledAddons from '../pages/InstalledAddons.svelte';
	import MyWorkshop from '../pages/MyWorkshop.svelte';
	import SidebarItem from './SidebarItem.svelte';
	import { activeItem } from '../navigation';
	import About, { PROJECT } from './About.svelte';
	import Icon from './Icon.svelte';
	import { BugReportIcon, InfoIcon, OpenInNewIcon, StarBorderIcon } from '../icons.js';
	import { invoke } from '@tauri-apps/api/core';
	import { isPublishing, leaveEditor } from '../addon-editor';
	import { isTaskRunning, Transaction } from '../transactions';

	let showingAbout = false;

	function selectPage(page) {
		$pages[page].created = true;
	}

	function showError(error) {
		new Transaction(-1, () => '').setError(error);
	}

	function chooseGame({ target }) {
		const id = target.value;
		target.value = AppData.game.id;
		if ($isPublishing || $downloaderJobs > 0 || isTaskRunning()) {
			showError('choose_game_busy');
			return;
		}
		leaveEditor(() => invoke('switch_game', { id }).catch(showError));
	}
</script>

<Sidebar id="nav-sidebar">
	<select id="game" aria-label={$_('game')} value={AppData.game.id} on:change={chooseGame}>
		<button type="button"><img src="/img/{AppData.game.id}/icon.jpg" alt="" width="20" height="20"/>{AppData.game.name}</button>
		{#each AppData.games as { id, name }}
			<option value={id}><img src="/img/{id}/icon.jpg" alt="" width="20" height="20"/>{name}</option>
		{/each}
	</select>
	{#each $pages as choice, i}
		{#if AppData.game.lists_installed_addons || !choice.needsInstalledAddons}
			<SidebarItem {activeItem} id={i} click={selectPage} jobs={choice.jobs}>{$_(choice.name)}</SidebarItem>
		{/if}
	{/each}

	<div id="credits" slot="footer">
		<div class="app">
			<img src="/img/logo.png" alt="" width="38" height="38"/>
			<div>
				<div class="name">Workshop Publisher</div>
				<div class="mono version">v{AppData.version}</div>
			</div>
		</div>
		<button type="button" class="row" on:click={() => showingAbout = true}><Icon svg={InfoIcon} size="1rem"/><span>{$_('credits.about_credits')}</span></button>
		<a class="row nostyle" href={PROJECT} target="_blank"><Icon svg={StarBorderIcon} size="1rem"/><span>{$_('credits.star_on_github')}</span><Icon svg={OpenInNewIcon} size=".85rem"/></a>
		<a class="row nostyle" href="{PROJECT}/issues/new" target="_blank"><Icon svg={BugReportIcon} size="1rem"/><span>{$_('report_problem')}</span><Icon svg={OpenInNewIcon} size=".85rem"/></a>
	</div>
</Sidebar>

<About active={showingAbout} close={() => showingAbout = false}/>

<style>
	:global(#nav-sidebar) {
		position: fixed;
		width: 26.04%;
		height: calc(100% - 70px);
		max-width: 250px;
		top: 70px;
		inset-inline-start: 0;
		background-color: var(--bg-sidebar);
		border-inline-end: 1px solid var(--border);
	}

	#game {
		flex: none;
		margin-bottom: var(--space-3);
		font-weight: 600;
	}

	#credits {
		display: flex;
		flex-direction: column;
		gap: 2px;
		padding-top: var(--space-3);
		border-top: 1px solid var(--border);
		font-size: .85rem;
		color: var(--text-secondary);
	}

	.app {
		display: flex;
		align-items: center;
		gap: var(--space-3);
		padding: 0 var(--space-2) var(--space-2);
	}
	.app img {
		flex: none;
	}
	.name {
		color: var(--text);
		font-weight: 600;
	}
	.version {
		color: var(--text-muted);
		font-size: .8em;
	}

	.row {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		min-height: 34px;
		padding: 0 var(--space-2);
		border-radius: var(--radius-md);
		color: var(--text-secondary);
		text-align: start;
		transition: background-color .1s, color .1s;
	}
	.row:hover, .row:focus-visible {
		background: var(--surface-hover);
		color: var(--text);
	}
	.row :global(svg) {
		flex: none;
	}
	.row span {
		flex: 1;
		min-width: 0;
	}
</style>
