<svelte:options accessors={true}/>

<script>
	import Icon from './Icon.svelte';
	import { CheckIcon, CloseIcon, ErrorIcon } from '../icons.js';
	import { tippyFollow } from '../tippy.js';
	import { _ } from 'svelte-i18n';
	import { translateError } from '../i18n';
	import { taskHeight, tasksMax, tasks, tasksNum } from '../transactions.js';
	import { onDestroy, onMount } from "svelte";
	import Loading from './Loading.svelte';

	export let transaction;
	export let statusTextFn;
	export let pos;

	export let expired = false;
	export let destroyed = false;

	let progress = 0;
	let error = null;
	let finished = false;
	let cancelled = false;

	let taskElem;

	let y = 0;
	export let shift = () => {
		let swingPos = pos;
		if ($tasksNum < $tasksMax)
			swingPos = (($tasksMax - $tasksNum) + pos);

		y = (swingPos * taskHeight) + (swingPos * (taskHeight / 2));
	}
	shift();
	let subscriptions = [tasksNum.subscribe(shift), tasksMax.subscribe(shift), tasks.subscribe(shift)];

	function unsubscribe() {
		for (let i = 0; i < subscriptions.length; i++)
			subscriptions[i]();
	}

	function destroy() {
		if (destroyed) return;
		unsubscribe();
		destroyed = true;
		$tasks = $tasks;
	}
	onDestroy(destroy);

	function expire() {
		if (destroyed || expired) return;
		expired = true;
		setTimeout(destroy, 500);
	}

	function finish() {
		if (finished || destroyed || expired) return;
		finished = true;
		let delay = setTimeout(expire, 2500);
		subscriptions.push(() => clearTimeout(delay));
	}

	function cancel() {
		if (finished || cancelled || destroyed || expired) return;
		cancelled = true;
		transaction.cancel();
		finish();
	}

	let statusText;
	onMount(() => {
		if (!transaction) {
			// Task message
			finish();
		} else {
			transaction?.listen(event => {
				if ('progress' in event) {
					progress = event.progress;
				} else if (event.finished) {
					finish();
				} else if (event.error) {
					error = [event.error, event.data];
					finish();
				} else if (event.cancelled) {
					cancelled = true;
					expire();
				}

				if (!finished && !cancelled && statusText) {
					statusText.textContent = statusTextFn(transaction);
				}
			});
		}
	});

	// TODO internationalize error strings
</script>

<div bind:this={taskElem} class="task" class:error={error || cancelled} class:pending={!finished} style="transform: translateY({y}px)" class:expired={expired}>
	<div>
		{#if !error && !cancelled}
			<div id="progress" style="width: {finished ? 100 : progress}%"></div>
		{/if}
		<div id="content">
			<div id="status">
				<Loading inline={true}/>
				<Icon svg={CheckIcon} id="finished"/>
				<Icon svg={ErrorIcon} id="error"/>
			</div>
			<div id="message">
				{#if error}
					{translateError(...error)}
				{:else if cancelled}
					{$_('cancelled')}
				{:else if finished}
					{#if transaction}
						{$_('done')}
					{:else}
						{statusTextFn}
					{/if}
				{:else if transaction}
					<span bind:this={statusText}>{statusTextFn({ progress: 0 })}</span>
				{/if}
			</div>
		</div>
		{#if transaction && !finished && !cancelled && !expired}
			<button type="button" class="cancel" aria-label={$_('cancel')} use:tippyFollow={$_('cancel')} on:click={cancel}><Icon svg={CloseIcon}/></button>
		{/if}
	</div>
</div>

<style>
	.task {
		z-index: 1;
		height: 49px;
		display: grid;
		align-items: center;

		grid-row: 1;
		grid-column: 1;

		transition: transform .2s ease-out, opacity .2s;
		opacity: 1;
	}
	.task:not(.pending) {
		z-index: -1;
	}
	.task > div {
		border: 1px solid var(--border-strong);
		border-radius: var(--radius-md);
		box-shadow: var(--shadow);
		overflow: hidden;
		min-height: 49px;
		background-color: var(--neutral);
		color: var(--neutral-foreground);

		position: relative;
		display: flex;
		align-items: center;

		transition: opacity .2s;
		animation: init .2s;
		opacity: 1;

		z-index: 1;
	}
	.task.expired > div {
		opacity: 0;
	}
	.task:not(.pending):not(.error) > div {
		color: var(--success-foreground);
	}
	.task.error #progress {
		display: none;
	}
	.task.error > div {
		background-color: var(--error);
		color: var(--error-foreground);
	}
	.task #progress {
		position: absolute;
		height: 100%;
		background-color: var(--success);
		z-index: -1;
	}
	.task :global(img), .task :global(.icon) {
		width: 1rem;
	}
	.task #content {
		padding: var(--space-2) 1rem;
		min-width: 0;
		flex: 1;
		display: flex;
		justify-content: center;
		align-items: center;
		font-weight: 600;
	}
	.task #message {
		display: -webkit-box;
		-webkit-box-orient: vertical;
		-webkit-line-clamp: 3;
		overflow: hidden;
		overflow-wrap: anywhere;
		line-height: 1.2;
	}
	.task .cancel {
		padding: 1rem;
		display: flex;
		position: absolute;
		inset-inline-end: 0;
	}
	.task.pending .cancel {
		pointer-events: all;
	}
	.task .cancel:focus-visible {
		outline-color: currentColor;
		outline-offset: -4px;
	}
	.task #status {
		display: grid;
		grid-template-columns: 1fr;
		grid-template-rows: 1fr;
		margin-inline-end: var(--space-2);
	}

	.task #status :global(.loading), .task #status :global(#finished), .task #status :global(#error) {
		grid-row: 1;
		grid-column: 1;
		transition: opacity .2s;
		opacity: 0;
	}
	.task.pending #status :global(.loading),
	.task:not(.pending):not(.error) #status :global(#finished) {
		opacity: 1;
	}
	.task.error #status :global(.loading) {
		opacity: 0;
	}
	.task.error #status :global(#error) {
		opacity: 1;
	}

	@keyframes init {
		from { opacity: 0 }
		to { opacity: 1 }
	}
</style>
