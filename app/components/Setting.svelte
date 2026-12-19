<script>
	import { Folder } from "akar-icons-svelte";
	import Switch from "./Switch.svelte";
	import * as dialog from '@tauri-apps/plugin-dialog';
	import { invoke } from '@tauri-apps/api/core';
	import { playSound } from "../sounds";
	import { _ } from "svelte-i18n";
	import { tippy } from '../tippy';

	export let id;
	export let type;
	export let value;
	export let choices = null;
	export let initial = null;
	export let beforeChange = null;
	export let afterChange = null;
	export let tooltip = null;

	if (!beforeChange && type === 'directory') {
		beforeChange = async (before, after) => {
			if (after.trim().length > 0) {
				if (!(await invoke('check_dir', { path: after }))) {
					return before;
				} else {
					playSound('success');
				}
			}
			return after;
		};
	}

	let prevVal = '';

	function browse() {
		const input = this.parentNode.querySelector(':scope > input');

		dialog.open({
			defaultPath: input.value.trim().length > 0 ? input.value : (input.placeholder.length > 0 ? input.placeholder : null),
			directory: true,
		}).then(async path => {
			if (path) {
				if (input.value === path) return;
				if (beforeChange) {
					const checkedVal = await beforeChange(prevVal, path);
					if (checkedVal === prevVal) {
						playSound('error');
						return;
					} else {
						input.value = checkedVal;
						prevVal = input.value;
					}
				} else {
					input.value = path;
				}
				if (afterChange) afterChange.call(input);
			}
		});
	}

	async function change() {
		if (this.value === prevVal) return;
		if (beforeChange) {
			this.value = await beforeChange(prevVal, this.value);
			if (this.value === prevVal) {
				playSound('error');
				return;
			}
		}
		prevVal = this.value;
		if (afterChange) afterChange.call(this);
	}
</script>

<setting use:tippy={tooltip}>
	{#if type === 'bool'}
		<div><Switch {id} {value} {beforeChange} {afterChange}><slot></slot></Switch></div>
	{:else if type === 'select'}
		<label class="name" for={id}><slot></slot></label>
		<select {id} {value} on:change={beforeChange || afterChange ? change : null} on:blur={beforeChange || afterChange ? change : null}>
			{#each choices as [key, label]}
				<option value={key}>
					{#if Array.isArray(label)}
						{$_(label[0])}
					{:else}
						{label}
					{/if}
				</option>
			{/each}
		</select>
	{:else if type === 'color'}
		<label class="name" for={id}><slot></slot></label>
		<input type="color" {id} name={id} value={'#' + value.toString(16).toLowerCase().padStart(6, '0')} on:change={beforeChange || afterChange ? change : null} required={initial == null ? true : null}/>
	{:else}
		<label class="name" for={id}><slot></slot></label>
		{#if type === 'directory'}
			<div class="path-container">
				<input type="text" dir="ltr" {id} name={id} placeholder={initial} {value} on:change={beforeChange || afterChange ? change : null} required={initial == null ? true : null}/>
				<button type="button" class="btn icon-only" aria-label={$_('browse')} on:click={browse}><Folder size="1rem"/></button>
			</div>
		{/if}
	{/if}
</setting>

<style>
	setting {
		display: flex;
		flex-direction: column;
	}
	setting > .name {
		font-size: .9em;
		padding-bottom: var(--space-2);
		color: var(--text-secondary);
	}
	setting:not(:last-child) {
		margin-bottom: var(--space-5);
	}

	input[type='color'] {
		padding: 2px;
		border: 1px solid var(--border);
		border-radius: var(--radius-md);
		background: var(--surface);
		width: 100%;
		height: 34px;
		cursor: pointer;
	}
	.path-container {
		display: flex;
		gap: var(--space-2);
	}
	.path-container > input {
		flex: 1;
		font-family: var(--font-mono);
	}
</style>
