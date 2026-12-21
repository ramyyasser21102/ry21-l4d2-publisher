<script context="module">
	export const AUTHOR = 'ramyyasser21102';
	export const PROJECT = `https://github.com/${AUTHOR}/workshop-publisher`;
</script>

<script>
	import { _ } from 'svelte-i18n';
	import Icon from './Icon.svelte';
	import { BugReportIcon, CloseIcon, OpenInNewIcon, ShieldIcon, StarBorderIcon } from '../icons.js';
	import Modal from './Modal.svelte';
	import PolicyDialog from './PolicyDialog.svelte';

	export let active;
	export let close;

	let showingPolicy = false;

	const people = [
		{ section: 'credits.development', name: 'RY21', handle: `@${AUTHOR}`, role: 'credits.developer', initials: 'RY21', url: `https://github.com/${AUTHOR}`, picture: `https://github.com/${AUTHOR}.png?size=80` },
		{ section: 'credits.acknowledgements', name: 'William Venner', role: 'credits.original_creator', initials: 'WV', url: 'https://github.com/WilliamVenner/gmpublisher/', picture: 'https://github.com/WilliamVenner.png?size=80' },
	];

	function removePicture() {
		this.remove();
	}
</script>

<Modal id="about-dialog" {active} cancel={close}>
	<div class="about" role="dialog" aria-modal="true" aria-labelledby="about-title">
		<button type="button" class="close" aria-label={$_('credits.close')} on:click={close}><Icon svg={CloseIcon} size="1rem"/></button>

		<header>
			<img class="app-icon" src="/img/logo.png" alt="" width="64" height="64"/>
			<h2 id="about-title">Workshop Publisher</h2>
			<div class="mono version">v{AppData.version}</div>
			<p>{$_('credits.description')}</p>
		</header>

		{#each people as person}
			<section>
				<h3>{$_(person.section)}</h3>
				<a class="person nostyle" href={person.url} target="_blank">
					<span class="avatar"><span>{person.initials}</span><img src={person.picture} alt="" width="40" height="40" on:error={removePicture}/></span>
					<span class="who">
						<span class="name"><span>{person.name}</span>{#if person.handle}<span class="handle" dir="ltr">{person.handle}</span>{/if}</span>
						<span class="role">{$_(person.role)}</span>
					</span>
					<Icon svg={OpenInNewIcon} size="1rem"/>
				</a>
			</section>
		{/each}

		<div class="actions">
			<a class="btn primary nostyle" href={PROJECT} target="_blank"><Icon svg={StarBorderIcon} size="1rem"/>{$_('credits.star_project')}</a>
			<a class="btn nostyle" href="{PROJECT}/issues/new" target="_blank"><Icon svg={BugReportIcon} size="1rem"/>{$_('credits.report_issue')}</a>
		</div>

		<button type="button" class="btn" on:click={() => showingPolicy = true}><Icon svg={ShieldIcon} size="1rem"/>{$_('policy.title')}</button>

		<p class="disclaimer">{$_('credits.not_affiliated')}</p>
	</div>
</Modal>

<PolicyDialog active={showingPolicy} close={() => showingPolicy = false}/>

<style>
	.about {
		position: relative;
		width: 420px;
		max-width: 100%;
		box-sizing: border-box;
		padding: var(--space-5);
		display: flex;
		flex-direction: column;
		gap: var(--space-4);
		color: var(--text);
	}
	.close {
		position: absolute;
		top: var(--space-3);
		inset-inline-end: var(--space-3);
		display: flex;
		padding: var(--space-1);
		border-radius: var(--radius-md);
		color: var(--text-muted);
	}
	.close:hover {
		background: var(--surface-hover);
		color: var(--text);
	}
	header {
		text-align: center;
	}
	.app-icon {
		display: block;
		margin: 0 auto var(--space-2);
	}
	h2 {
		margin: 0;
		font-size: 1.3em;
	}
	.version {
		color: var(--text-muted);
	}
	header p {
		margin: var(--space-2) 0 0;
		color: var(--text-secondary);
		font-size: .9em;
	}
	h3 {
		margin: 0 0 var(--space-2);
		font-size: .72em;
		font-weight: 600;
		letter-spacing: .06em;
		text-transform: uppercase;
		color: var(--text-muted);
	}
	.person {
		display: flex;
		align-items: center;
		gap: var(--space-3);
		padding: var(--space-2);
		border: 1px solid var(--border);
		border-radius: var(--radius-md);
		background: var(--surface);
		color: var(--text-muted);
		transition: background-color .1s, border-color .1s;
	}
	.person:hover {
		background: var(--surface-hover);
		border-color: var(--border-strong);
		color: var(--text);
	}
	.avatar {
		position: relative;
		flex: none;
		width: 40px;
		height: 40px;
		border-radius: 50%;
		overflow: hidden;
		display: flex;
		align-items: center;
		justify-content: center;
		background: var(--bg-sidebar);
		color: var(--text-secondary);
		font-size: .7em;
		font-weight: 600;
	}
	.avatar img {
		position: absolute;
		inset: 0;
	}
	.who {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
	}
	.name {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		column-gap: var(--space-2);
		color: var(--text);
		font-weight: 600;
	}
	.handle {
		color: var(--text-muted);
		font-weight: 400;
		font-size: .9em;
	}
	.role {
		color: var(--text-secondary);
		font-size: .85em;
	}
	.actions {
		display: flex;
		gap: var(--space-2);
	}
	.actions .btn {
		flex: 1;
	}
	.disclaimer {
		margin: 0;
		text-align: center;
		font-size: .75em;
		color: var(--text-muted);
	}
</style>
