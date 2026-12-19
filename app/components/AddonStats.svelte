<script>
	import { tippyFollow } from '../tippy';

	export let subscriptions = 0;
	export let score = 0;

	$: percentage = Math.round(score * 10000) / 100 + '%';
	$: earnedStars = Math.round(score * 5);
</script>

<div class="stats">
	<span class="subscriptions">
		<svg viewBox="0 0 512 512" aria-hidden="true"><path transform="translate(42.666667 42.666667)" d="M256,7.10542736e-15 C314.910373,7.10542736e-15 362.666667,47.7562934 362.666667,106.666667 C362.666667,107.563566 362.655597,108.45788 362.633587,109.34948 C399.454306,118.806817 426.666667,152.225515 426.666667,192 C426.666667,238.657016 389.221912,276.56834 342.744476,277.321901 L341.333333,277.333333 L234.666,277.333 L234.666,353.819 L277.333333,311.163444 L307.503223,341.333333 L213.333333,435.503223 L119.163444,341.333333 L149.333333,311.163444 L191.999,353.818 L191.999,277.333 L106.666667,277.333333 L106.66516,276.854872 C46.863213,271.465057 7.10542736e-15,221.205273 7.10542736e-15,160 C7.10542736e-15,95.1985894 52.5319227,42.6666667 117.333333,42.6666667 C133.980113,42.6666667 149.817204,46.1333553 164.162052,52.384178 C182.732693,21.026092 216.910893,7.10542736e-15 256,7.10542736e-15 Z"/></svg>
		{subscriptions}
	</span>
	<span class="score" role="img" aria-label={percentage} use:tippyFollow={percentage}>
		{#each { length: 5 } as _star, i}
			<svg class:earned={i < earnedStars} viewBox="0 0 32 32" aria-hidden="true"><path d="M 30.335938 12.546875 L 20.164063 11.472656 L 16 2.132813 L 11.835938 11.472656 L 1.664063 12.546875 L 9.261719 19.394531 L 7.140625 29.398438 L 16 24.289063 L 24.859375 29.398438 L 22.738281 19.394531 Z"/></svg>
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
	svg {
		flex: none;
		width: 14px;
		height: 14px;
		fill: var(--border-strong);
	}
	.subscriptions svg {
		width: 16px;
		height: 16px;
	}
	.subscriptions svg, .earned {
		fill: var(--accent);
	}
</style>
