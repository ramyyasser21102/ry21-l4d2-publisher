<script>
	import { tick } from 'svelte';

	export let id = null;
	export let active = false;
	export let cancel = null;
	export let padding = null;

	let modal;
	let previouslyFocused = null;
	function doCancel(e) {
		if (cancel && e.target === modal)
			cancel();
	}

	function keydown(e) {
		const isTyping = document.activeElement.matches('input[type="text"], textarea, select');
		if (active && cancel && !isTyping && (e.keyCode === 27 || e.key === 'Escape')) {
			e.stopPropagation();
			cancel();
		}
	}

	$: {
		if (modal) {
			if (active) {
				previouslyFocused = document.activeElement;
				tick().then(() => modal?.focus());
			} else {
				previouslyFocused?.focus();
				previouslyFocused = null;
			}
		}
	}
</script>

<modal id={id} on:click={doCancel} bind:this={modal} class:active={active} on:keydown={keydown} tabindex="0">
	<div class="hide-scroll" style={padding ? ('padding:' + padding) : null}>
		<slot></slot>
	</div>
</modal>

<style>
	modal {
		visibility: hidden;
		opacity: 0;
		transition: opacity .12s, visibility 0s .12s;
		background-color: var(--backdrop);
		outline: none;

		position: fixed;
		width: 100%;
		height: 100%;
		top: 0;
		left: 0;
		z-index: 999;
	}
	modal.active {
		visibility: visible;
		opacity: 1;
		transition: opacity .12s;
	}
	modal > div {
		position: absolute;
		top: 0;
		left: 0;
		bottom: 0;
		right: 0;
		margin: auto;

		background-color: var(--bg);
		border: 1px solid var(--border);
		border-radius: var(--radius-lg);
		box-shadow: var(--shadow);

		width: min-content;
		height: min-content;
		max-width: 90%;
		max-height: 90%;
	}
</style>
