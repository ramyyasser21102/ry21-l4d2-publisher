import { get, writable } from 'svelte/store';
import { activeItem, MY_WORKSHOP_PAGE } from './navigation.js';

export const editedAddon = writable(undefined);
export const hasUnsavedChanges = writable(false);
export const pendingLeave = writable(null);
export const isPublishing = writable(false);
export const workshopListVersion = writable(0);

export function refreshWorkshopList() {
	workshopListVersion.update(version => version + 1);
}

export function closeEditor() {
	hasUnsavedChanges.set(false);
	editedAddon.set(undefined);
}

export function leaveEditor(next = closeEditor) {
	if (get(hasUnsavedChanges)) {
		pendingLeave.set(next);
	} else {
		next();
	}
}

export function discardChanges() {
	const next = get(pendingLeave);
	pendingLeave.set(null);
	hasUnsavedChanges.set(false);
	next();
}

export function openAddon(addon) {
	const current = get(editedAddon);
	if (current !== undefined && current?.id === addon?.id) {
		activeItem.set(MY_WORKSHOP_PAGE);
		return;
	}
	leaveEditor(() => {
		editedAddon.set(addon);
		activeItem.set(MY_WORKSHOP_PAGE);
	});
}
