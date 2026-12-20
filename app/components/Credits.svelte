<script>
	import { _ } from 'svelte-i18n';
	import { AUTHOR, PROJECT } from './About.svelte';
	import Icon from './Icon.svelte';
	import { StarBorderIcon } from '../icons.js';

	function removePicture() {
		this.remove();
	}
</script>

<div>
	<a href="https://github.com/WilliamVenner/gmpublisher/" target="_blank"><img src="https://github.com/WilliamVenner.png?size=40" alt="" width="20" height="20" on:error={removePicture}/><span>{$_('based_on')}</span></a>
	<a href="https://github.com/{AUTHOR}" target="_blank"><img src="https://github.com/{AUTHOR}.png?size=40" alt="" width="20" height="20" on:error={removePicture}/><span>{$_('created_by', { values: { name: `RY21 (@${AUTHOR})` } })}</span></a>
	<a href={PROJECT} target="_blank"><Icon svg={StarBorderIcon} size="16"/>{$_('star_project')}</a>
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
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		color: var(--text-muted);
		transition: color .1s;
	}
	a:hover {
		color: var(--text);
	}
	img {
		flex: none;
		border-radius: 50%;
	}
</style>
