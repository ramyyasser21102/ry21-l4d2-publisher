<script>
	import { Steam } from '../steam';
	import AddonEditor from '../components/AddonEditor.svelte';
	import AddonScroller from '../components/AddonScroller.svelte';
	import { editedAddon, openAddon, refreshWorkshopList, workshopListVersion } from '../addon-editor';
	import { activeItem, MY_WORKSHOP_PAGE } from '../navigation';
	import { onDestroy, tick } from 'svelte';

	function getPage(page) {
		return Steam.getMyWorkshop(page);
	}

	onDestroy(activeItem.subscribe(item => {
		if (item === MY_WORKSHOP_PAGE) refreshWorkshopList();
	}));

	let openedFrom = null;
	async function editPublishedAddon(event, addon) {
		openedFrom = event.currentTarget;
		openAddon(await addon);
	}
	function publishNewAddon(event) {
		openedFrom = event.currentTarget;
		openAddon(null);
	}

	onDestroy(editedAddon.subscribe(async addon => {
		if (addon !== undefined) return;
		await tick();
		openedFrom?.focus();
		openedFrom = null;
	}));
</script>

<div id="my-workshop" hidden={$editedAddon !== undefined}>
	{#key $workshopListVersion}
		<AddonScroller {getPage} onClick={editPublishedAddon} onNewAddonClick={publishNewAddon}/>
	{/key}
</div>

{#if $editedAddon !== undefined}
	{#key $editedAddon}
		<AddonEditor addon={$editedAddon}/>
	{/key}
{/if}

<style>
	#my-workshop:not([hidden]) {
		height: 100%;
	}
</style>
