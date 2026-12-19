import test from 'node:test';
import assert from 'node:assert/strict';
import { get } from 'svelte/store';
import { closeEditor, discardChanges, editedAddon, hasUnsavedChanges, leaveEditor, openAddon, pendingLeave } from './addon-editor.js';
import { activeItem } from './navigation.js';

const first = { id: 1 };
const second = { id: 2 };

function reset() {
	closeEditor();
	pendingLeave.set(null);
	activeItem.set(0);
}

test('opening an addon shows it on the My Workshop page', () => {
	reset();
	activeItem.set(3);
	openAddon(first);
	assert.equal(get(editedAddon), first);
	assert.equal(get(activeItem), 0);
});

test('without changes the editor closes or switches at once', () => {
	reset();
	openAddon(first);
	openAddon(second);
	assert.equal(get(editedAddon), second);
	leaveEditor();
	assert.equal(get(editedAddon), undefined);
});

test('unsaved changes are kept until they are discarded', () => {
	reset();
	openAddon(first);
	hasUnsavedChanges.set(true);
	activeItem.set(2);
	openAddon(second);
	assert.equal(get(editedAddon), first);
	assert.equal(get(activeItem), 2);

	discardChanges();
	assert.equal(get(editedAddon), second);
	assert.equal(get(activeItem), 0);
	assert.equal(get(hasUnsavedChanges), false);
	assert.equal(get(pendingLeave), null);
});

test('opening the addon that is already open returns to it', () => {
	reset();
	openAddon(first);
	hasUnsavedChanges.set(true);
	activeItem.set(2);
	openAddon({ id: 1 });
	assert.equal(get(editedAddon), first);
	assert.equal(get(activeItem), 0);
	assert.equal(get(pendingLeave), null);
});

test('a new addon is different from a closed editor', () => {
	reset();
	openAddon(null);
	assert.equal(get(editedAddon), null);
	hasUnsavedChanges.set(true);
	openAddon(null);
	assert.equal(get(pendingLeave), null);
});
