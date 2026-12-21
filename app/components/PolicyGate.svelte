<script>
	import { _ } from 'svelte-i18n';
	import { getCurrentWindow } from '@tauri-apps/api/window';
	import Icon from './Icon.svelte';
	import { WarningIcon } from '../icons.js';
	import Modal from './Modal.svelte';
	import PolicyText from './PolicyText.svelte';

	export let active;
	export let accept;

	let hasAgreed = false;

	function decline() {
		getCurrentWindow().destroy();
	}
</script>

<Modal {active}>
	<div class="gate" role="dialog" aria-modal="true" aria-label={$_('policy.title')}>
		<header>
			<img src="/img/logo.png" alt="" width="48" height="48"/>
			<div>
				<h2>{$_('policy.title')}</h2>
				<p>{$_('policy.purpose')}</p>
			</div>
		</header>
		<div class="prohibited"><Icon svg={WarningIcon} size="1.3rem"/><strong>{$_('policy.prohibited')}</strong></div>
		<PolicyText/>
		<label>
			<input type="checkbox" bind:checked={hasAgreed}/>
			<span>{$_('policy.acknowledge')}</span>
		</label>
		<div class="buttons">
			<button type="button" class="btn" on:click={decline}>{$_('policy.decline')}</button>
			<button type="button" class="btn primary" disabled={!hasAgreed} on:click={accept}>{$_('policy.accept')}</button>
		</div>
	</div>
</Modal>

<style>
	.gate {
		width: 600px;
		max-width: 100%;
		padding: var(--space-5);
		display: flex;
		flex-direction: column;
		gap: var(--space-4);
		color: var(--text);
	}
	.gate > :global(.policy) {
		height: clamp(8rem, 30vh, 24rem);
	}
	header {
		display: flex;
		align-items: center;
		gap: var(--space-4);
	}
	img {
		flex: none;
	}
	h2 {
		margin: 0;
		font-size: 1.3em;
	}
	p {
		margin: var(--space-1) 0 0;
		color: var(--text-secondary);
		font-size: .9em;
	}
	.prohibited {
		display: flex;
		align-items: center;
		gap: var(--space-3);
		color: var(--status-warning-text);
	}
	.prohibited strong {
		font-weight: 600;
	}
	.prohibited > :global(svg) {
		flex: none;
	}
	label {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		line-height: 1.4;
		cursor: pointer;
	}
	input {
		flex: none;
		margin: 3px 0 0;
	}
	.buttons {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--space-2);
	}
</style>
