<script>
	import { _ } from 'svelte-i18n';
	import Icon from './Icon.svelte';
	import { CloseIcon } from '../icons.js';
	import Modal from './Modal.svelte';
	import PolicyText from './PolicyText.svelte';

	export let active;
	export let close;
</script>

<Modal {active} cancel={close}>
	<div class="dialog" role="dialog" aria-modal="true" aria-label={$_('policy.title')}>
		<header>
			<h2>{$_('policy.title')}</h2>
			<button type="button" aria-label={$_('credits.close')} on:click={close}><Icon svg={CloseIcon} size="1rem"/></button>
		</header>
		<PolicyText/>
	</div>
</Modal>

<style>
	.dialog {
		width: 560px;
		max-width: 100%;
		padding: var(--space-5);
		color: var(--text);
	}
	.dialog > :global(.policy) {
		max-height: 60vh;
	}
	header {
		display: flex;
		align-items: center;
		gap: var(--space-3);
		margin-bottom: var(--space-4);
	}
	h2 {
		flex: 1;
		margin: 0;
		font-size: 1.3em;
	}
	button {
		display: flex;
		padding: var(--space-1);
		border-radius: var(--radius-md);
		color: var(--text-muted);
	}
	button:hover {
		background: var(--surface-hover);
		color: var(--text);
	}
</style>
