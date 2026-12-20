<script>
	import { _ } from 'svelte-i18n';

	const AUTHOR = 'ramyyasser21102';
	const PROJECT = `https://github.com/${AUTHOR}/ry21-workshop-publisher`;
</script>

<div>
	<a href="https://github.com/WilliamVenner/gmpublisher/" target="_blank">{$_('based_on')}</a>
	<a href="https://github.com/{AUTHOR}" target="_blank">{$_('created_by', { values: { name: `RY21 (@${AUTHOR})` } })}</a>
	<a href={PROJECT} target="_blank">★ {$_('star_project')}</a>
	<a href="{PROJECT}/issues/new" target="_blank">{$_('report_problem')}</a>
</div>

<style>
	div {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: var(--space-1);
		line-height: 1.5;
	}
	a {
		color: var(--text-muted);
		transition: color .1s;
	}
	a:hover {
		color: var(--text);
	}
</style>
