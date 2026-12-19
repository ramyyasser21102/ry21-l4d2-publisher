<script>
	export let id;
	export let activeItem;
	export let click = null;
	export let jobs = null;
</script>

<button type="button" class="item" class:active={$activeItem == id} aria-current={$activeItem == id ? 'page' : undefined} on:click={() => { $activeItem = id; if (click) click(id) }}>
	<span><slot></slot></span>
	{#if jobs}
		<div class="jobs" class:active={$jobs > 0}>{$jobs}</div>
	{/if}
</button>

<style>
	.item {
		display: flex;
		align-items: center;
		flex: none;
		width: 100%;
		min-height: 34px;
		padding: var(--space-2) var(--space-3);
		border-radius: var(--radius-sm);
		color: var(--text-secondary);
		text-align: start;
		transition: background-color .1s, color .1s;
	}
	.item:hover {
		background-color: var(--surface);
		color: var(--text);
	}
	.item.active {
		background-color: var(--surface);
		box-shadow: var(--selected-marker);
		color: var(--accent);
		font-weight: 600;
	}
	.item > span {
		flex: 1;
	}
	.jobs {
		padding: 2px 6px;
		background-color: var(--accent);
		color: var(--accent-foreground);
		border-radius: var(--radius-sm);
		font-family: var(--font-mono);
		font-size: .75em;
		font-weight: 600;
		white-space: nowrap;
		opacity: 0;
		transition: opacity .1s;
	}
	.jobs.active {
		opacity: 1;
	}
</style>
