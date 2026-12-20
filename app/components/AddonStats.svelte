<script>
	import { tippyFollow } from '../tippy';
	import Icon from './Icon.svelte';
	import { CloudDownloadIcon, StarIcon } from '../icons.js';

	export let subscriptions = 0;
	export let score = 0;

	$: percentage = Math.round(score * 10000) / 100 + '%';
	$: earnedStars = Math.round(score * 5);
</script>

<div class="stats">
	<span class="subscriptions">
		<Icon svg={CloudDownloadIcon} size="16"/>
		{subscriptions}
	</span>
	<span class="score" role="img" aria-label={percentage} use:tippyFollow={percentage}>
		{#each { length: 5 } as _star, i}
			<Icon svg={StarIcon} size="14" class={i < earnedStars ? 'earned' : ''}/>
		{/each}
	</span>
</div>

<style>
	.stats, .subscriptions, .score {
		display: flex;
		align-items: center;
	}
	.stats {
		justify-content: space-between;
		color: var(--text-secondary);
		font-family: var(--font-mono);
		font-size: .8em;
	}
	.subscriptions {
		gap: 6px;
	}
	.score {
		gap: 2px;
	}
	.stats :global(svg) {
		flex: none;
		fill: var(--border-strong);
	}
	.subscriptions :global(svg), .score :global(.earned) {
		fill: var(--accent);
	}
</style>
