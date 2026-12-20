<script>
	import { tippy } from '../tippy';
	import { _ } from 'svelte-i18n';
	import Icon from './Icon.svelte';
	import { RssFeedIcon, WarningIcon } from '../icons.js';
	import { invoke } from '@tauri-apps/api/core';
	import { listen } from '@tauri-apps/api/event';
	import Search from './Search.svelte';
	import Settings from './Settings.svelte';
	import { playSound } from '../sounds';

	let timeOfDay = 'morning';
	{
		const hours = new Date().getHours();

		// morning   = 04:00 - 11:59
		// afternoon = 12:00 - 16:59
		// evening   = 17:00 - 03:59

		if (hours >= 12 || hours < 4) {
			if (hours >= 12 && hours <= 16) {
				timeOfDay = 'afternoon';
			} else {
				timeOfDay = 'evening';
			}
		}
	}

	let steamConnected = false;
	let connectionLost = false;
	{
		invoke('is_steam_connected').then(connected => {
			if (connected) connectionLost = false;
			steamConnected = connected;
		});

		listen('SteamConnected', () => {
			if (!steamConnected && connectionLost) {
				playSound('success');
				connectionLost = false;
			}
			steamConnected = true;
		});

		listen('SteamDisconnected', () => {
			if (steamConnected) {
				playSound('error');
				connectionLost = true;
			}
			steamConnected = false;
		});
	}

	let steamUser = invoke('get_current_user');

	$: title = $_('titles.' + AppData.game.id);
</script>

<nav>
	{#await steamUser}
		<img src="/img/steam_anonymous.jpg" id="avatar"/>
		<span id="greeting">{$_('greetings.' + timeOfDay + '.anon', { values: { title } })}</span>
	{:then [name, avatar]}
		<img src="data:image/png;base64,{avatar}" id="avatar"/>
		<span id="greeting">{$_('greetings.' + timeOfDay, { values: { title, name } })}</span>
	{:catch}
		<img src="/img/steam_anonymous.jpg" id="avatar"/>
		<span id="greeting">{$_('greetings.' + timeOfDay + '.anon', { values: { title } })}</span>
	{/await}

	<Search/>

	{#if steamConnected}
		<span class="nav-icon" use:tippy={$_('steam_connected')}><Icon svg={RssFeedIcon} id="steam-connection" size="1.5rem"/></span>
	{:else}
		<span class="nav-icon" use:tippy={$_('steam_disconnected')}><Icon svg={WarningIcon} class="icon error" id="steam-connection" size="1.5rem"/></span>
	{/if}

	<Settings/>
</nav>

<style>
	nav {
		position: fixed;
		width: 100%;
		height: 70px;
		min-height: 70px;
		max-height: 70px;
		padding-block: var(--space-3);
		padding-inline: var(--space-3) var(--space-5);
		background-color: var(--bg-sidebar);
		border-bottom: 1px solid var(--border);
		top: 0;
		left: 0;
		display: flex;
		align-items: center;
		z-index: 998;
	}
	#avatar {
		border: 1px solid var(--border);
		border-radius: var(--radius-md);
		margin-inline-end: var(--space-3);
		height: 100%;
	}

	:global(nav .nav-icon) {
		color: var(--text-muted);
		transition: color .1s;
	}
	:global(nav .nav-icon:hover) {
		color: var(--text);
	}
	:global(nav .nav-icon:not(:last-child)) {
		margin-inline-end: var(--space-4);
	}
	:global(#steam-connection.error) {
		color: var(--status-danger-text);
	}
	:global(#steam-connection:not(.error)) {
		color: var(--status-success-text);
	}

	#greeting {
		font-size: 1.2em;
		font-weight: 500;
	}
</style>
