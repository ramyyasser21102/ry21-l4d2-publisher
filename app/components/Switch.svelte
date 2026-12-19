<script>
	import { playSound, stopSound } from "../sounds";

	export let id;
	export let value = false;
	export let beforeChange = null;
	export let afterChange = null;

	let checked = value;

	let checkbox;
	async function toggle(e) {
		e.preventDefault();
		e.stopPropagation();

		const newValue = !checked;

		if (beforeChange) {
			const override = await beforeChange(newValue);
			if (override != newValue) return;
		}

		checkbox.checked = newValue;
		checked = newValue;

		stopSound('btn-on');
		stopSound('btn-off');
		playSound(checked ? 'btn-on' : 'btn-off');

		if (afterChange) afterChange.call(checkbox);
	}

	function toggleWithKeyboard(e) {
		if (e.key === ' ' || e.key === 'Enter') toggle(e);
	}
</script>

<span class="switch-container">
	<label for={id} id="{id}-label"><slot></slot></label>
	<div class="switch" role="switch" tabindex="0" aria-checked={checked} aria-labelledby="{id}-label" on:click={toggle} on:keydown={toggleWithKeyboard} class:checked={checked}>
		<input type="checkbox" id={id} name={id} checked={value ? true : null} bind:this={checkbox}/>
		<div class="circle"></div>
	</div>
</span>

<style>
	.switch-container {
		display: inline-flex;
		align-items: center;
		cursor: pointer;
	}
	.switch-container > label {
		margin-inline-end: var(--space-3);
		cursor: pointer;
	}

	.switch > input {
		visibility: hidden;
		position: absolute;
		width: 0;
		height: 0;
		pointer-events: none;
	}
	.switch {
		position: relative;
		width: 36px;
		height: 20px;
		border: 1px solid var(--border-strong);
		border-radius: var(--radius-md);
		background-color: var(--surface);
		transition: background-color .1s;
		display: inline-flex;
	}
	.switch > .circle {
		position: absolute;
		top: 2px;
		inset-inline-start: 2px;
		width: 14px;
		height: 14px;
		border-radius: var(--radius-sm);
		background-color: var(--text-muted);
		transition: inset-inline-start .1s;
	}
	.switch.checked {
		background-color: var(--accent);
		border-color: var(--accent);
	}
	.switch.checked > .circle {
		inset-inline-start: 18px;
		background-color: var(--accent-foreground);
	}
</style>
