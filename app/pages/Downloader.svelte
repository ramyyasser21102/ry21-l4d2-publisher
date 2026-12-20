<script context="module">
	export const JOB_TYPE_DOWNLOAD = 0;
	export const JOB_TYPE_EXTRACT = 1;

	export const downloaderJobs = writable(0);
</script>

<script>
	import Icon from '../components/Icon.svelte';
	import { CloseIcon, CloudDownloadIcon, CreateNewFolderIcon, ErrorIcon, FolderIcon, LinkIcon } from '../icons.js';
	import { _ } from 'svelte-i18n';
	import { gameValues } from '../i18n';
	import { invoke } from '@tauri-apps/api/core';
	import { listen } from '@tauri-apps/api/event';
	import DestinationSelect from '../components/DestinationSelect.svelte';
	import { Transaction } from '../transactions';
	import * as dialog from '@tauri-apps/plugin-dialog';
	import { tippyFollow } from '../tippy';
	import { playSound } from '../sounds';
	import Modal from '../components/Modal.svelte';
	import DownloaderEmpty from '../components/DownloaderEmpty.svelte';
	import DownloaderJob from '../components/DownloaderJob.svelte';
	import Loading from '../components/Loading.svelte';
	import { Steam } from '../steam';
	import { workshopIds } from '../workshop-ids';
	import { addWaiting, inDisplayOrder, isRunning } from '../downloader-list';
	import { writable } from 'svelte/store';

	let extractingJobs = [];
	let downloadingJobs = [];

	let extractingWorkers = 0;
	let downloadingWorkers = 0;
	let lookups = 0;

	function pushTransaction(jobType, args) {
		const timestamp = new Date().getTime();
		var incrWorkers = true;

		switch(jobType) {
			case JOB_TYPE_DOWNLOAD:
				downloadingWorkers++;

				var [transaction] = args;
				var job = {
					transaction,
					timestamp,
					type: JOB_TYPE_DOWNLOAD,
				};
				transaction.listen(event => {
					if (event.finished || event.cancelled) {
						if (incrWorkers) {
							downloadingWorkers--;
							incrWorkers = false;
						}
						const index = downloadingJobs.findIndex(elem => elem.transaction === transaction);
						if (index != -1) {
							downloadingJobs.splice(index, 1);
						}
					} else if (event.stream) {
						const [tag, data] = event.data;
						if (tag === 0) {
							job.ws_id = data;
							dropWaitingDownload(data);
							downloadingJobs.push(job);
						} else if (tag === 1) {
							job.size = data;
						}
					} else if (event.error) {
						if (incrWorkers) {
							downloadingWorkers--;
							incrWorkers = false;
						}
					}
					downloadingJobs = downloadingJobs;
				});
				break;

			case JOB_TYPE_EXTRACT:
				extractingWorkers++;

				var [transaction, srcPath, fileName, ws_id] = args;

				var job = {
					transaction,
					timestamp,
					ws_id,
					srcPath,
					fileName,
					type: JOB_TYPE_EXTRACT,
				};
				extractingJobs.push(job);
				extractingJobs = extractingJobs;

				transaction.listen(event => {
					if (event.finished) {
						if (incrWorkers) {
							extractingWorkers--;
							incrWorkers = false;
						}
						job.path = event.data;
					} else if (event.stream) {

						const [vpkName, size] = event.data;

						if (vpkName) {
							job.fileName = vpkName;
						} else if (srcPath) {
							Steam.getAddon(srcPath).then(vpk => {
								if (vpk?.installed?.title) {
									job.fileName = vpk.installed.title;
									extractingJobs = extractingJobs;
								}
							});
						}

						job.size = size;

					} else if (event.error) {
						if (incrWorkers) {
							extractingWorkers--;
							incrWorkers = false;
						}
					} else if (event.cancelled) {
						if (incrWorkers) {
							extractingWorkers--;
							incrWorkers = false;
						}
						const index = extractingJobs.findIndex(elem => elem.transaction === transaction);
						if (index != -1) {
							extractingJobs.splice(index, 1);
						}
					}
					extractingJobs = extractingJobs;
				});
				break;
		}
	}

	let hasInvalidInput = false;
	function parseInput(e) {
		const text = e.clipboardData?.getData('text') ?? this.value;
		hasInvalidInput = false;
		if (text.trim().length === 0) return;

		const ids = workshopIds(text);
		if (ids.length === 0) {
			hasInvalidInput = true;
			playSound('error');
			return;
		}

		if (e.clipboardData) {
			e.preventDefault();
			e.stopPropagation();
		}
		this.value = '';

		findAddons(ids);

		playSound('success');
	}
	async function findAddons(ids) {
		lookups++;
		try {
			const found = await invoke('find_workshop_addons', { ids });
			const additions = found.map(({ id, size }) => ({ type: JOB_TYPE_DOWNLOAD, ws_id: id, size }));
			downloadingJobs = addWaiting(downloadingJobs, additions, 'ws_id');
		} finally {
			lookups--;
		}
	}
	function dropWaitingDownload(id) {
		downloadingJobs = downloadingJobs.filter(job => !job.waiting || job.ws_id !== id);
	}

	function startDownloads(jobs) {
		const started = new Set(jobs);
		downloadingJobs = downloadingJobs.filter(job => !started.has(job));
		invoke('workshop_download', { ids: jobs.map(job => job.ws_id) });
	}
	function startExtractions(jobs) {
		const started = new Set(jobs);
		extractingJobs = extractingJobs.filter(job => !started.has(job));
		invoke('downloader_extract_vpks', { vpks: jobs.map(job => ({ path: job.srcPath, workshopId: job.downloadedId })) });
	}

	function checkEmptyInput() {
		if (this.value.length === 0) hasInvalidInput = false;
	}

	function showFocusTip() {
		this.setAttribute('placeholder', $_('download-input-tip'));
	}
	function hideFocusTip() {
		this.setAttribute('placeholder', $_('download-input'));
	}

	function setDestination(extractDestination) {
		destinationModal = false;
		AppSettings.extract_destination = extractDestination;

		invoke('update_settings', { settings: AppSettings });
	}
	let destinationModal = false;
	function openDestination() {
		destinationModal = true;
	}
	function cancelDestination() {
		destinationModal = false;
	}

	listen('ExtractionStarted', ({ payload: [transaction_id, srcPath, fileName, ws_id] }) => {
		pushTransaction(JOB_TYPE_EXTRACT, [new Transaction(transaction_id), srcPath, fileName, ws_id]);
	});

	listen('DownloadReady', ({ payload: [srcPath, ws_id, size] }) => {
		dropWaitingDownload(ws_id);
		extractingJobs = addWaiting(extractingJobs, [{ type: JOB_TYPE_EXTRACT, srcPath, ws_id, downloadedId: ws_id, size }], 'srcPath');
	});

	listen('DownloadStarted', ({ payload: transaction_id }) => {
		pushTransaction(JOB_TYPE_DOWNLOAD, [new Transaction(transaction_id)]);
	});

	function browseVPK() {
		dialog.open({
			multiple: true,
			filters: [{
				name: $_('vpk_type_name', { values: gameValues() }),
				extensions: [AppData.game.format]
			}]
		}).then(files => {
			if (files && files.length > 0) {
				addChosenVPKs(files);
			}
		});
	}

	function addChosenVPKs(paths) {
		for (const path of paths) delete Steam.Addons[path];
		const additions = paths.map(srcPath => ({ type: JOB_TYPE_EXTRACT, srcPath, fileName: srcPath.split(/[\\/]/).pop() }));
		extractingJobs = addWaiting(extractingJobs, additions, 'srcPath');

		for (const job of extractingJobs.filter(job => job.waiting && paths.includes(job.srcPath))) {
			Steam.getAddon(job.srcPath).then(vpk => {
				if (!vpk?.installed) return;
				job.fileName = vpk.installed.title ?? job.fileName;
				job.ws_id ??= vpk.installed.id;
				job.size = vpk.installed.size;
				extractingJobs = extractingJobs;
			});
		}
	}

	function removeJobs(jobs) {
		const removed = new Set(jobs);
		const isKept = job => !job.waiting || !removed.has(job);
		downloadingJobs = downloadingJobs.filter(isKept);
		extractingJobs = extractingJobs.filter(isKept);

		for (const { transaction } of jobs.filter(job => !job.waiting)) {
			if (transaction.finished) {
				transaction.emit({ cancelled: true });
			} else {
				transaction.cancel();
			}
		}
	}

	let jobsToRemove = [];
	let isRemovingAll = true;
	let isConfirmingRemoval = false;
	function askToRemoveAll(jobs) {
		jobsToRemove = jobs;
		isRemovingAll = true;
		isConfirmingRemoval = true;
	}
	function askToRemove(job) {
		if (isRunning(job)) {
			jobsToRemove = [job];
			isRemovingAll = false;
			isConfirmingRemoval = true;
		} else {
			removeJobs([job]);
		}
	}
	function cancelRemoval() {
		isConfirmingRemoval = false;
	}
	function confirmRemoval() {
		removeJobs([...jobsToRemove]);
		isConfirmingRemoval = false;
	}

	function openAll() {
		for (let i = 0; i < extractingJobs.length; i++) {
			const job = extractingJobs[i];
			if (job.path) {
				invoke('open', { path: job.path });
			}
		}
	}

	$: waitingDownloads = downloadingJobs.filter(job => job.waiting);
	$: waitingExtractions = extractingJobs.filter(job => job.waiting);
	$: {
		downloaderJobs.set(extractingWorkers + downloadingWorkers);
	}
</script>

<main class="hide-scroll">
	<div id="top-controls">
		<button type="button" class="btn icon-only" aria-label={$_('bulk_extract_vpks', { values: gameValues() })} on:click={browseVPK} use:tippyFollow={$_('bulk_extract_vpks', { values: gameValues() })}>
			<Icon svg={FolderIcon} size="1.2rem"/>
		</button>
		<div id="download-input-container">
			<input type="text" id="download-input" dir="ltr" class:error={hasInvalidInput} aria-invalid={hasInvalidInput} placeholder={$_('download-input')} on:paste={parseInput} on:change={parseInput} on:input={checkEmptyInput} on:focus={showFocusTip} on:blur={hideFocusTip}/>
			{#if hasInvalidInput}
				<Icon svg={ErrorIcon} size="1rem"/>
			{:else}
				<Icon svg={LinkIcon} size="1rem"/>
			{/if}
		</div>
	</div>

	<div id="layout">
		<div id="downloading">
			<h2>
				<Icon svg={CloudDownloadIcon} size="2rem"/>
				{$_('downloading')}
				{#if downloadingWorkers > 0 || lookups > 0}
					<span class="working"><Loading size="1.2rem" inline/></span>
				{/if}
			</h2>
			<div class="table hide-scroll panel">
				<table>
					<thead>
						<tr>
							<th class="controls"></th>
							<th class="details">{$_('addon')}</th>
							<th class="speed">{$_('speed')}</th>
							<th class="total">{$_('total_filesize')}</th>
							<th class="progress">{$_('progress')}</th>
						</tr>
					</thead>
					<tbody>
						{#each inDisplayOrder(downloadingJobs) as job (job)}
							<DownloaderJob {job} remove={askToRemove} start={job => startDownloads([job])}/>
						{/each}
					</tbody>
				</table>
				{#if downloadingJobs.length === 0}
					<DownloaderEmpty title={$_('downloading_empty')} hint={$_('downloading_empty_hint')}>
						<a class="btn" href="https://steamcommunity.com/app/{AppData.game.app_id}/workshop/" target="_blank">{$_('open_workshop')}</a>
					</DownloaderEmpty>
				{/if}
			</div>
			<div class="buttons">
				<button type="button" class="btn primary" disabled={waitingDownloads.length === 0} on:click={() => startDownloads(waitingDownloads)}>{$_('download_all')}</button>
				<button type="button" class="btn" disabled={downloadingJobs.length === 0} on:click={() => askToRemoveAll(downloadingJobs)}>{$_('remove_all')}</button>
			</div>
		</div>

		<div id="extracting">
			<h2>
				<Icon svg={CreateNewFolderIcon} size="2rem"/>
				{$_('extracting')}
				{#if extractingWorkers > 0}
					<span class="working"><Loading size="1.2rem" inline/></span>
				{/if}
			</h2>
			<div class="table hide-scroll panel">
				<table>
					<thead>
						<tr>
							<th class="controls"><Icon svg={CloseIcon} size="1rem"/><Icon svg={LinkIcon} size="1rem"/></th>
							<th class="details">{$_('addon')}</th>
							<th class="speed">{$_('speed')}</th>
							<th class="total">{$_('total_filesize')}</th>
							<th class="progress">{$_('progress')}</th>
						</tr>
					</thead>
					<tbody>
						{#each inDisplayOrder(extractingJobs) as job (job)}
							<DownloaderJob {job} remove={askToRemove} start={job => startExtractions([job])}/>
						{/each}
					</tbody>
				</table>
				{#if extractingJobs.length === 0}
					<DownloaderEmpty title={$_('extracting_empty')} hint={$_('extracting_empty_hint', { values: gameValues() })} unpacking>
						<button type="button" class="btn" on:click={openDestination}>{$_('set_destination')}</button>
					</DownloaderEmpty>
				{/if}
			</div>
			<div class="buttons">
				<button type="button" class="btn primary" disabled={waitingExtractions.length === 0} on:click={() => startExtractions(waitingExtractions)}>{$_('extract_all')}</button>
				<button type="button" class="btn" disabled={!extractingJobs.some(job => job.path)} on:click={openAll}>{$_('open_all')}</button>
				<button type="button" class="btn" disabled={extractingJobs.length === 0} on:click={() => askToRemoveAll(extractingJobs)}>{$_('remove_all')}</button>
			</div>
		</div>
	</div>

	<DestinationSelect text={$_('set_destination')} active={destinationModal} callback={setDestination} cancel={cancelDestination} forceCreateFolder={true}/>

	<Modal id="confirm-remove-all" active={isConfirmingRemoval} cancel={cancelRemoval} padding="1.5rem">
		<div class="confirmation">
			<h2>{$_(isRemovingAll ? 'remove_all' : 'editor.remove')}</h2>
			<p>{$_(isRemovingAll ? 'remove_all_warning' : 'remove_running_warning')}</p>
			<div class="buttons">
				<button type="button" class="btn" on:click={cancelRemoval}>{$_('cancel')}</button>
				<button type="button" class="btn danger" on:click={confirmRemoval}>{$_(isRemovingAll ? 'remove_all' : 'editor.remove')}</button>
			</div>
		</div>
	</Modal>
</main>

<style>
	main {
		display: flex;
		flex-direction: column;
		height: 100%;
		padding: var(--space-5);
	}

	h2 {
		display: flex;
		align-items: center;
	}
	h2 > :global(.icon) {
		margin-inline-end: var(--space-2);
		color: var(--accent);
	}

	#layout {
		flex: 1;
		display: grid;
		grid-gap: var(--space-5);
		height: 100%;
		min-height: 0;
	}
	@media (orientation: portrait) {
		#layout {
			grid-template-columns: 1fr;
			grid-template-rows: calc(50% - 0.75rem) calc(50% - 0.75rem);
		}
		#layout > #extracting {
			grid-row: 2;
			grid-column: 1;
		}
		#layout > #downloading {
			grid-row: 1;
			grid-column: 1;
		}
	}
	@media (orientation: landscape) {
		#layout {
			grid-template-columns: calc(50% - 0.75rem) calc(50% - 0.75rem);
			grid-template-rows: 1fr;
		}
		#layout > #extracting {
			grid-row: 1;
			grid-column: 2;
		}
		#layout > #downloading {
			grid-row: 1;
			grid-column: 1;
		}
	}
	#layout > div {
		display: flex;
		flex-direction: column;
		height: 100%;
	}
	#layout h2 {
		margin-top: 0;
		margin-bottom: var(--space-3);
	}
	#layout .table {
		display: flex;
		flex-direction: column;
		position: relative;
		flex: 1;
		height: 100%;
		flex-basis: 0;
	}
	#layout .table table {
		width: 100%;
		border-collapse: collapse;
	}
	#layout .table thead tr {
		font-size: .8em;
		background-color: var(--surface);
		color: var(--text-secondary);
		border-bottom: 1px solid var(--border);
	}
	#layout .table th {
		text-align: center;
		padding: 6px var(--space-2);
	}
	#layout .table th.controls {
		width: 1px;
		padding-inline-end: 0;
		white-space: nowrap;
	}
	#layout .table th.controls > :global(*) {
		visibility: hidden;
	}
	#layout .table th.speed, #layout .table th.total {
		text-align: end;
		width: 10%;
		min-width: 5rem;
	}
	#layout .table th.progress {
		width: 22%;
	}
	@media (max-width: 1150px) {
		#layout .table th.speed, #layout .table th.total {
			display: none;
		}
	}
	#layout .working {
		display: flex;
		margin-inline-start: var(--space-3);
		color: var(--text-muted);
	}

	#top-controls {
		display: flex;
		gap: var(--space-2);
		margin-bottom: var(--space-4);
	}
	#download-input-container {
		position: relative;
		flex: 1;
	}
	#download-input-container :global(.icon) {
		position: absolute;
		top: calc(50% - .5rem);
		inset-inline-start: .8rem;
		color: var(--text-muted);
	}
	#download-input {
		padding-inline: 2.5rem;
	}
	:global(#download-input.error + .icon) {
		color: var(--status-danger-text) !important;
	}
	#download-input:focus + :global(.icon) {
		color: var(--text);
	}

	.buttons {
		display: flex;
		gap: var(--space-2);
		margin-top: var(--space-2);
	}
	.buttons .btn {
		flex: 1;
		padding-inline: var(--space-1);
	}

	.confirmation {
		width: 22rem;
		max-width: 100%;
	}
	.confirmation h2 {
		margin: 0;
	}
	.confirmation p {
		line-height: 1.5;
	}
</style>
