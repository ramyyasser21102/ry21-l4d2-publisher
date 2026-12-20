<script>
	import Credits from './Credits.svelte';
	import DestinationSelect from './DestinationSelect.svelte';
	import Logo from './Logo.svelte';
	import { destinationFolder } from '../extract-destination';
	import { tippy } from '../tippy';
	import { getLocaleFromNavigator, _ } from 'svelte-i18n';
	import Icon from './Icon.svelte';
	import { ErrorIcon, SettingsIcon } from '../icons.js';
	import * as dialog from '@tauri-apps/plugin-dialog';
	import Modal from './Modal.svelte';
	import Sidebar from './Sidebar.svelte';
	import { writable } from 'svelte/store';
	import SidebarItem from './SidebarItem.svelte';
	import Setting from './Setting.svelte';
	import { playSound } from '../sounds';
	import { invoke } from '@tauri-apps/api/core';
	import { switchLanguage } from '../i18n';

	let active = false;
	function toggle() {
		active = !active;
		destination = AppSettings.extract_destination;
		checkLogs();
	}

	let activeItem = writable('general');

	function saveSettings(e) {
		e.preventDefault();
		invoke('update_settings', { settings: AppSettings }).then(checkLogs);
	}

	let saveLogs = AppSettings.save_logs;
	let logsFailed = false;
	async function checkLogs() {
		logsFailed = AppSettings.save_logs && !(await invoke('is_saving_logs'));
	}

	const isFolder = path => invoke('check_dir', { path });

	async function chooseLogFolder(isOn) {
		if (!isOn || (AppSettings.logs && await isFolder(AppSettings.logs))) return isOn;
		const folder = await dialog.open({ directory: true });
		if (!folder) return false;
		AppSettings.logs = folder;
		return true;
	}

	async function requireFolder(before, after) {
		return after.trim() && await isFolder(after) ? after : before;
	}

	function changeLogs() {
		afterChange.call(this);
		saveLogs = AppSettings.save_logs;
	}

	async function validateGameDir(before, after) {
		if (after.trim().length > 0) {
			if (!(await invoke('validate_game_dir', { path: after }))) {
				return before.trim().length > 0 ? before : null;
			} else {
				playSound('success');
			}
		}
		return after;
	}

	let form;
	function afterChange() {
		if (this.type === 'checkbox') {
			AppSettings[this.id] = this.checked;
		} else if (typeof this.value === 'string') {
			const trimmed = this.value.trim();
			AppSettings[this.id] = trimmed.length > 0 ? trimmed : null;
		} else {
			AppSettings[this.id] = this.value;
		}
		form.requestSubmit();
	}

	function changeGameFolder() {
		const folder = this.value.trim();
		if (folder) AppSettings.game_folders[AppData.game.id] = folder;
		else delete AppSettings.game_folders[AppData.game.id];
		form.requestSubmit();
	}

	function changeAccessibility() {
		afterChange.call(this);
		applyAccessibility();
	}

	let destination = AppSettings.extract_destination;
	let choosingDestination = false;
	function chooseDestination(chosen) {
		choosingDestination = false;
		destination = AppSettings.extract_destination = chosen;
		form.requestSubmit();
	}

	const languages = [
		['default', ['settings.general.automatic']],
		['en', 'English'],
	];
	for (let lang in window.APP_LANGUAGES) {
		if (lang === 'en') continue;
		languages.push([lang, window.APP_LANGUAGES[lang]?.LANGUAGE_NAME ?? lang]);
	}
	function chooseLanguage() {
		if (this.value === 'default') {
			AppSettings.language = null;
			switchLanguage(getLocaleFromNavigator());
		} else {
			AppSettings.language = this.value;
			switchLanguage(this.value);
		}
		form.requestSubmit();
	}

	const extractOverwriteModes = [
		['Overwrite', ['settings.extract_overwrite_mode.overwrite']],
		['Recycle', ['settings.extract_overwrite_mode.recycle']],
		['Delete', ['settings.extract_overwrite_mode.delete']]
	];
</script>

<Modal id="settings" active={active} cancel={toggle}>
	<Sidebar id="settings-sidebar">
		<SidebarItem {activeItem} id="general">{$_('settings.general.general')}</SidebarItem>
		<SidebarItem {activeItem} id="paths">{$_('settings.paths.paths')}</SidebarItem>
		<SidebarItem {activeItem} id="accessibility">{$_('settings.accessibility.accessibility')}</SidebarItem>
		<SidebarItem {activeItem} id="about">{$_('settings.about.about')}</SidebarItem>
	</Sidebar>

	<form id="content" class="hide-scroll" on:submit={saveSettings} bind:this={form}>
		{#if $activeItem === 'general'}
			<Setting id="language" type="select" value={AppSettings.language ?? 'default'} choices={languages} afterChange={chooseLanguage}>{$_('settings.general.language')}</Setting>
			<Setting {afterChange} id="sounds" type="bool" value={AppSettings.sounds}>{$_('settings.general.sounds')}</Setting>
			<Setting beforeChange={chooseLogFolder} afterChange={changeLogs} id="save_logs" type="bool" value={AppSettings.save_logs} hint={$_('settings.general.save_logs_hint')}>{$_('settings.general.save_logs')}</Setting>
			{#if saveLogs}
				<Setting beforeChange={requireFolder} {afterChange} id="logs" type="directory" value={AppSettings.logs}>{$_('settings.general.logs')}</Setting>
			{/if}
			{#if logsFailed}
				<p id="logs-failed" role="alert"><Icon svg={ErrorIcon} size="1rem"/> {$_('settings.general.logs_failed')}</p>
			{/if}
		{:else if $activeItem === 'paths'}
			<Setting afterChange={changeGameFolder} id="game" type="directory" initial={AppData.game_dir ?? $_('ERR_UNKNOWN')} value={AppSettings.game_folders[AppData.game.id] ?? null} beforeChange={validateGameDir}>{$_('settings.paths.game', { values: { game: AppData.game.name } })}</Setting>
			<Setting {afterChange} id="downloads" type="directory" initial={AppData.main_dir} value={AppSettings.downloads} hint={$_('settings.paths.downloads_hint')}>{$_('settings.paths.downloads')}</Setting>
			<Setting id="extract_destination" type="directory" value={destinationFolder(destination, AppData, PATH_SEPARATOR)} onBrowse={() => choosingDestination = true}>{$_('settings.paths.extract_destination')}</Setting>
			<Setting {afterChange} id="extract_overwrite_mode" type="select" value={AppSettings.extract_overwrite_mode} choices={extractOverwriteModes}>{$_('settings.extract_overwrite_mode.extract_overwrite_mode')}</Setting>
			<h3>{$_('settings.paths.advanced')}</h3>
			<Setting {afterChange} id="user_data" type="directory" initial={AppData.user_data_dir} value={AppSettings.user_data} hint={$_('settings.paths.user_data_hint')}>{$_('settings.paths.user_data')}</Setting>
			<Setting {afterChange} id="temp" type="directory" initial={AppData.temp_dir} value={AppSettings.temp} hint={$_('settings.paths.temp_hint')}>{$_('settings.paths.temp')}</Setting>
		{:else if $activeItem === 'accessibility'}
			<Setting afterChange={changeAccessibility} id="color_blind" type="bool" value={AppSettings.color_blind} hint={$_('settings.accessibility.color_blind_hint')}>{$_('settings.accessibility.color_blind')}</Setting>
			<Setting afterChange={changeAccessibility} id="reduce_motion" type="bool" value={AppSettings.reduce_motion} hint={$_('settings.accessibility.reduce_motion_hint')}>{$_('settings.accessibility.reduce_motion')}</Setting>
		{:else if $activeItem === 'about'}
			<div id="about">
				<Logo/>
				<h2>Workshop Publisher</h2>
				<div class="mono">v{AppData.version}</div>
				<a class="color" href="https://github.com/ramyyasser21102/workshop-publisher" target="_blank">{$_('settings.about.project')}</a>
				<Credits/>
			</div>
		{/if}
	</form>
</Modal>

<DestinationSelect text={$_('set_destination')} active={choosingDestination} callback={chooseDestination} cancel={() => choosingDestination = false} forceCreateFolder={true}/>

<button type="button" class="nav-icon" aria-label={$_('settings.settings')} use:tippy={$_('settings.settings')} on:click={toggle}><Icon svg={SettingsIcon} size="1.5rem" id="settings"/></button>

<style>
	:global(#settings-sidebar) {
		width: 200px;
		background-color: var(--bg-sidebar);
		border-inline-end: 1px solid var(--border);
	}
	:global(#settings > div) {
		display: flex;
		flex-direction: row;
		width: 42rem;
		height: 30rem;
	}
	#content {
		flex: 1;
		display: flex;
		flex-direction: column;
		padding: var(--space-5);
	}
	h3 {
		margin: var(--space-2) 0 var(--space-4);
		padding-top: var(--space-5);
		border-top: 1px solid var(--border);
	}
	#logs-failed {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		margin: 0;
		font-size: .9em;
		color: var(--status-danger-text);
	}
	#about {
		margin: auto;
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: var(--space-3);
		text-align: center;
	}
	#about h2 {
		margin: 0;
	}
	#about > :global(#logo) {
		width: 7rem;
	}
</style>
