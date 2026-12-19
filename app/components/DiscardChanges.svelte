<script>
	import { _ } from 'svelte-i18n';
	import Modal from './Modal.svelte';
	import { discardChanges, pendingLeave } from '../addon-editor';

	function keepEditing() {
		$pendingLeave = null;
	}
</script>

<Modal id="discard-changes" active={$pendingLeave !== null} cancel={keepEditing} padding="1.5rem">
	<div class="confirmation">
		<h2>{$_('editor.discard_title')}</h2>
		<p>{$_('editor.discard_text')}</p>
		<div class="buttons">
			<button type="button" class="btn" on:click={keepEditing}>{$_('editor.keep_editing')}</button>
			<button type="button" class="btn danger" on:click={discardChanges}>{$_('editor.discard')}</button>
		</div>
	</div>
</Modal>

<style>
	.confirmation {
		width: 24rem;
		max-width: 100%;
	}
	h2 {
		margin: 0;
	}
	p {
		line-height: 1.5;
	}
	.buttons {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--space-2);
	}
</style>
