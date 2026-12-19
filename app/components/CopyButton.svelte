<script>
	import { _ } from 'svelte-i18n';
	import { Check, Copy } from 'akar-icons-svelte';
	import { onDestroy } from 'svelte';

	export let text;

	let copied = false;
	let timer;
	async function copy() {
		if (!text) return;
		await navigator.clipboard.writeText(text);
		copied = true;
		clearTimeout(timer);
		timer = setTimeout(() => copied = false, 2000);
	}
	onDestroy(() => clearTimeout(timer));
</script>

<button type="button" class="btn" class:disabled={!text} aria-disabled={!text} on:click={copy}>
	{#if copied}<Check size="1rem"/>{:else}<Copy size="1rem"/>{/if}
	<span aria-live="polite">{$_(copied ? 'editor.copied' : 'editor.copy')}</span>
</button>
