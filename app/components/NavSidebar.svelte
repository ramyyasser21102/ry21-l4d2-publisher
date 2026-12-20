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
	import Credits from './Credits.svelte';
	import Logo from './Logo.svelte';
	import { invoke } from '@tauri-apps/api/core';
	import { isPublishing, leaveEditor } from '../addon-editor';
	import { isTaskRunning, Transaction } from '../transactions';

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
		<SidebarItem {activeItem} id={i} click={selectPage} jobs={choice.jobs}>{$_(choice.name)}</SidebarItem>
	{/each}

	<div id="credits" slot="footer">
		<Logo/><br>
		Workshop Publisher v{AppData.version}<br>
		<Credits/>
	</div>
</Sidebar>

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
		text-align: center;
		font-size: .8rem;
		padding-top: var(--space-4);
		border-top: 1px solid var(--border);
		line-height: 1.8em;
		color: var(--text-secondary);
	}

	:global(#nav-sidebar #logo) {
		margin-bottom: var(--space-2);
		width: min(calc(100% - 1rem), 64px);
		height: auto;
	}
</style>
