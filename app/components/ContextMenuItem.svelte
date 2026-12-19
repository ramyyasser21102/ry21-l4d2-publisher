<script>
	import { clickOnEnter } from '../keyboard';

	export let click = null;
</script>

<main role="menuitem" tabindex="-1" on:keydown={clickOnEnter} on:click={click}>
	<slot name="icon"></slot>
	<slot name="label"></slot>
</main>

<style>
	main {
		display: flex;
		align-items: center;
		padding: var(--space-2) var(--space-3);
		cursor: pointer;
		transition: background-color .1s;
	}
	main > :global(*:not(:last-child)) {
		margin-inline-end: var(--space-2);
	}
	main:focus-visible {
		outline-offset: -2px;
	}
	main:hover, main:focus {
		background-color: var(--surface-hover);
	}
</style>
