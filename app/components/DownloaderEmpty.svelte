<script>
	export let title;
	export let hint;
	export let unpacking = false;
</script>

<div class="empty">
	<svg viewBox="0 0 48 48" aria-hidden="true">
		<path d="M8 26v14a2 2 0 0 0 2 2h28a2 2 0 0 0 2-2V26"/>
		<path d="M5 20h10l3 6h12l3-6h10v6h-5M5 20v6h5"/>
		<path d="M14 34h6M14 38h10"/>
		{#if unpacking}
			<path class="arrow" d="M24 18.5v-13M18.5 10.5l5.5-5.5 5.5 5.5"/>
		{:else}
			<path class="arrow" d="M24 5v13M18.5 13l5.5 5.5 5.5-5.5"/>
		{/if}
	</svg>
	<div class="title">{title}</div>
	<div class="hint">{hint}</div>
	<slot></slot>
</div>

<style>
	.empty {
		position: sticky;
		inset-inline-start: 0;
		flex: 1 0 auto;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		box-sizing: border-box;
		width: 100%;
		padding: var(--space-4);
		line-height: 1.5;
		text-align: center;
	}
	svg {
		width: 72px;
		height: 72px;
		fill: none;
		stroke: var(--text-muted);
		stroke-width: 2;
		stroke-linecap: round;
		stroke-linejoin: round;
	}
	.arrow {
		stroke: var(--accent);
	}
	.title {
		margin-top: var(--space-3);
		font-weight: 600;
	}
	.hint {
		max-width: 18rem;
		margin-top: var(--space-1);
		margin-bottom: var(--space-4);
		font-size: .9em;
		color: var(--text-secondary);
	}
	@media (prefers-reduced-motion: no-preference) {
		.arrow {
			animation: nudge 2.4s ease-in-out infinite;
		}
	}
	@keyframes nudge {
		50% {
			transform: translateY(3px);
		}
	}
</style>
