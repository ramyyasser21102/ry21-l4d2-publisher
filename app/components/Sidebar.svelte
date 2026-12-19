<script>
	export let id = null;
</script>

<sidebar {id}>
	<div><slot></slot></div>
	<slot name="footer"></slot>
</sidebar>

<style>
	sidebar {
		padding: var(--space-4) var(--space-3);
		display: flex;
		flex-direction: column;
	}
	sidebar > div:first-child {
		flex: 1;
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
	}
</style>
