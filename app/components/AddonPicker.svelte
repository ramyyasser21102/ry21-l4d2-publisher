<script>
	import { _ } from 'svelte-i18n';
	import { Steam } from '../steam';
	import AddonScroller from './AddonScroller.svelte';
	import Modal from './Modal.svelte';

	export let active;
	export let pick;
	export let cancel;
</script>

<Modal id="addon-picker" {active} {cancel}>
	<h2>{$_('editor.pick_addon')}</h2>
	{#if active}
		<AddonScroller getPage={page => Steam.getMyWorkshop(page)} onClick={async (_event, addon) => pick(await addon)}/>
	{/if}
</Modal>

<style>
	:global(#addon-picker > div) {
		display: flex;
		flex-direction: column;
		width: 56rem;
		height: 36rem;
	}
	h2 {
		margin: 0;
		padding: var(--space-5) var(--space-5) 0;
	}
</style>
