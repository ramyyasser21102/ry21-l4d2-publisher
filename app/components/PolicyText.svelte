<script>
	import { _, locale } from 'svelte-i18n';
	import { textDirection } from '../locale.js';
	import { policyBlocks } from '../policy.js';
	import arabic from '../../ACCEPTABLE_USE_POLICY.ar.md?raw';
	import english from '../../ACCEPTABLE_USE_POLICY.md?raw';

	const policies = { ar: policyBlocks(arabic), en: policyBlocks(english) };

	$: language = $locale?.split('-')[0] === 'ar' ? 'ar' : 'en';
</script>

<div class="policy panel select" role="region" aria-label={$_('policy.title')} lang={language} dir={textDirection(language)}>
	{#each policies[language] as { heading, text, items }}
		{#if heading}
			<h3 class="select">{heading}</h3>
		{:else if items}
			<ul>
				{#each items as item}<li class="select">{item}</li>{/each}
			</ul>
		{:else}
			<p class="select">{text}</p>
		{/if}
	{/each}
</div>

<style>
	.policy {
		overflow: auto;
		padding: var(--space-4);
		line-height: 1.5;
		font-size: .9em;
		text-align: start;
		color: var(--text-secondary);
	}
	h3 {
		margin: var(--space-4) 0 var(--space-1);
		font-size: 1em;
		color: var(--text);
	}
	h3:first-child {
		margin-top: 0;
	}
	p, ul {
		margin: 0 0 var(--space-2);
	}
	ul {
		padding-inline-start: var(--space-5);
	}
</style>
