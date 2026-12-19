import { writable } from 'svelte/store';

export const MY_WORKSHOP_PAGE = 0;
export const activeItem = writable(MY_WORKSHOP_PAGE);
