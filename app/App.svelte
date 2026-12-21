<script>
	import { _ } from 'svelte-i18n';
	import TasksOverlay from './components/TasksOverlay.svelte';
	import Navbar from './components/Navbar.svelte';
	import NavSidebar, { pages } from './components/NavSidebar.svelte';
	import { activeItem } from './navigation';
	import DiscardChanges from './components/DiscardChanges.svelte';
	import ContextMenuContainer from './components/ContextMenuContainer.svelte';
	import PolicyGate from './components/PolicyGate.svelte';
	import { needsAcknowledgement, POLICY_VERSION } from './policy';
	import { invoke } from '@tauri-apps/api/core';

	let isPolicyPending = needsAcknowledgement(AppSettings);
	function acceptPolicy() {
		AppSettings.accepted_policy_version = POLICY_VERSION;
		invoke('update_settings', { settings: AppSettings });
		isPolicyPending = false;
	}
</script>

<main inert={isPolicyPending || undefined}>

	<TasksOverlay/>

	<ContextMenuContainer/>

	<DiscardChanges/>

	<Navbar/>

	<NavSidebar/>

	<div id="content">
		{#if !$pages[$activeItem].persist && !$pages[$activeItem].background}
			<svelte:component this={$pages[$activeItem].component}/>
		{/if}
		{#each $pages as page, i}
			{#if page.background || (page.persist && page.created)}
				<div class="persist" class:active={$activeItem == i}><svelte:component this={page.component}/></div>
			{/if}
		{/each}
	</div>

</main>

<PolicyGate active={isPolicyPending} accept={acceptPolicy}/>

<style>
	main {
		width: 100%;
		height: 100%;
	}

	#content {
		width: 100%;
		height: 100%;
		padding-top: 70px;
		padding-inline-start: min(26.04%, 250px);
	}
	#content .persist {
		height: 100%;
	}
	#content .persist:not(.active) {
		display: none;
	}
</style>
