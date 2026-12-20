<script>
	import Icon from './Icon.svelte';
	import { CloseIcon, ErrorIcon, LinkIcon } from '../icons.js';
	import Dead from "./Dead.svelte";
	import { _ } from 'svelte-i18n';
	import { Steam } from '../steam';
	import filesize from 'filesize';
	import { tippyFollow } from '../tippy';
	import { JOB_TYPE_EXTRACT } from '../pages/Downloader.svelte';
	import { invoke } from '@tauri-apps/api/core';
	import { translateError } from '../i18n';

	function calculateSpeed(timestamp, progress, total) {
		if (total > 0 && progress > 0) {
			const elapsed = ((new Date().getTime() - timestamp) / 1000);
			if (elapsed > 0) {
				return filesize((total * (progress / 100)) / elapsed);
			}
		}
		return filesize(0);
	}

	export let job;
	export let remove;
	export let start;

	function deadCallback() {
		if (!job.transaction.error && !job.transaction.finished) {
			job.transaction.setError("ERR_ITEM_NOT_FOUND");
		}
	}
</script>

<tr>
	<td class="controls">
		<button type="button" aria-label={$_('cancel')} on:click={() => remove(job)}><Icon svg={CloseIcon} size="1rem"/></button>
		{#if job.ws_id}
			<a target="_blank" href="https://steamcommunity.com/sharedfiles/filedetails/?id={job.ws_id}"><Icon svg={LinkIcon} size="1rem"/></a>
		{/if}
	</td>
	<td class="details"><bdi>
		{#if job.ws_id}
			{#await Steam.getWorkshopAddon(job.ws_id, job.type !== JOB_TYPE_EXTRACT && !job.waiting ? deadCallback : undefined)}
				{#if job.fileName}
					{job.fileName}
				{:else}
					{job.ws_id}
				{/if}
			{:then metadata}
				{#if !metadata || metadata.dead}
					{#if job.fileName}
						<Dead inline/>&nbsp;{job.fileName}
					{:else}
						<Dead inline/>&nbsp;{job.ws_id}
					{/if}
				{:else}
					{metadata.title}
				{/if}
			{:catch}
				{#if job.fileName}
					<Dead inline/>&nbsp;{job.fileName}
				{:else}
					<Dead inline/>&nbsp;{job.ws_id}
				{/if}
			{/await}
		{:else}
			{job.fileName ?? '¯\\_(ツ)_/¯'}
		{/if}
	</bdi></td>
	<td class="speed">
		{#if job.waiting}
			<span class="waiting">{$_('waiting_to_start')}</span>
		{:else if !job.transaction.finished && !job.transaction.error && job.transaction.progress > 0 && job.transaction.progress < 100 && !!job.size}
			<bdi dir="ltr">{calculateSpeed(job.timestamp, job.transaction.progress, job.size) + '/s'}</bdi>
		{/if}
	</td>
	<td class="total">
		{#if !!job.size}
			<bdi dir="ltr">{filesize(job.size)}</bdi>
		{/if}
	</td>
	{#if job.waiting}
		<td class="progress">
			<button type="button" class="start" on:click={() => start(job)}>{$_(job.type === JOB_TYPE_EXTRACT ? 'extract' : 'download')}</button>
		</td>
	{:else if job.type === JOB_TYPE_EXTRACT && job.transaction.finished}
		<td class="progress">
			<button type="button" class="open" on:click={() => invoke('open', { path: job.path })}>{$_('open').toLocaleUpperCase()}</button>
		</td>
	{:else if job.transaction.error}
		<td class="progress filled" use:tippyFollow={translateError(...job.transaction.error)}>
			<div class="progress error" style="width: calc(100% - .6rem)"></div>
			<div class="pct"><Icon svg={ErrorIcon} size="1rem"/> {$_('error')}</div>
		</td>
	{:else}
		<td class="progress">
			<div class="progress" style="width: calc({job.transaction.progress}% - .6rem)"></div>
			<div class="pct">
				{job.transaction.progress === 0 ? $_(job.transaction.status ?? 'queued') : (job.transaction.progress + '%')}
			</div>
		</td>
	{/if}
</tr>

<style>
	tr {
		font-size: .85em;
		text-align: start;
		border-bottom: 1px solid var(--border);
		transition: background-color .1s;
	}
	tr:nth-child(2n) {
		background-color: var(--row-alt);
	}
	tr:hover {
		background-color: var(--surface-hover);
	}
	td {
		word-break: break-word;
		padding: 6px var(--space-2);
	}
	td.progress {
		text-align: center;
		position: relative;
		z-index: 1;
		width: 22%;
		font-weight: 600;
	}
	td.progress:not(.filled) .pct {
		-webkit-text-stroke: 4px var(--bg);
		paint-order: stroke fill;
	}
	div.progress {
		position: absolute;
		height: calc(100% - .6rem);
		margin: .3rem;
		top: 0;
		inset-inline-start: 0;
		z-index: -1;
		border-radius: var(--radius-sm);
		background-color: var(--neutral);
	}
	div.progress.error {
		background-color: var(--error);
	}
	td.progress.filled {
		color: var(--error-foreground);
	}
	td.progress::before {
		content: '';
		position: absolute;
		height: calc(100% - .6rem);
		width: calc(100% - .6rem);
		margin: .3rem;
		top: 0;
		inset-inline-start: 0;
		z-index: -2;
		border-radius: var(--radius-sm);
		background-color: var(--bg);
	}
	.open, .start {
		display: block;
		width: 100%;
		padding-inline: var(--space-1);
		white-space: nowrap;
		border-radius: var(--radius-sm);
	}
	.start {
		background-color: var(--accent);
		color: var(--accent-foreground);
	}
	.start:hover {
		background-color: var(--accent-hover);
	}
	.waiting {
		font-family: var(--font-body);
		color: var(--text-secondary);
	}
	.open {
		background-color: var(--success);
		color: var(--success-foreground);
	}
	.speed, .total {
		text-align: end;
		width: 10%;
		min-width: 5rem;
		font-family: var(--font-mono);
	}
	@media (max-width: 1150px) {
		.speed, .total {
			display: none;
		}
	}
	.controls {
		width: 1px;
		white-space: nowrap;
		text-align: center;
		padding-inline-end: 0;
		color: var(--text-secondary);
	}
	.controls > * {
		display: inline-block;
	}
	.controls > button:hover {
		color: var(--status-danger-text);
	}
	.controls > a:hover {
		color: var(--accent);
	}
</style>
