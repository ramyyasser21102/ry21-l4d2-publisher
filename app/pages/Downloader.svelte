<script context="module">
	export const JOB_TYPE_DOWNLOAD = 0;
	export const JOB_TYPE_EXTRACT = 1;

	export const downloaderJobs = writable(0);
</script>

<script>
	import { CloudDownload, Cross, Folder, FolderAdd, LinkChain } from 'akar-icons-svelte';
	import { _ } from 'svelte-i18n';
	import { invoke } from '@tauri-apps/api/core';
	import { listen } from '@tauri-apps/api/event';
	import DestinationSelect from '../components/DestinationSelect.svelte';
	import { Transaction } from '../transactions';
	import * as dialog from '@tauri-apps/plugin-dialog';
	import { tippyFollow } from '../tippy';
	import { playSound } from '../sounds';
	import Modal from '../components/Modal.svelte';
	import DownloaderJob from '../components/DownloaderJob.svelte';
	import { Steam } from '../steam';
	import { writable } from 'svelte/store';

	let extractingJobs = [];
	let downloadingJobs = [];

	let extractingWorkers = 0;
	let downloadingWorkers = 0;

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
									if (vpk.installed.ws_id && !job.ws_id) job.ws_id = vpk.installed.ws_id;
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

	const RE_DELIMETERS = /(?:, *|\n+|\t+| +)/g;
	const RE_WORKSHOP_ID = /^(\d+)|(?:https?:\/\/(?:www\.)?steamcommunity\.com\/(?:sharedfiles\/filedetails|workshop(?:\/filedetails)?)(?:\/?.*(?:\?|&)id=(\d+)(?=$|&)|\/(\d+)$))/gmi;
	function parseInput(e) {
		let input = this.value;
		if (e.clipboardData) {
			input = e.clipboardData.getData('text') ?? '';
		}
		input = input.trim().replace(RE_DELIMETERS, '\n');
		if (input.length === 0) {
			this.classList.remove('error');
			return;
		}

		var ids = {};
		var result;
		while ((result = RE_WORKSHOP_ID.exec(input)) !== null) {
			const id = result[1] ?? result[2] ?? result[3];
			if (!id || id in ids || !parseInt(id)) continue;
			ids[id] = true;
		}

		var ids = Object.keys(ids);
		if (e.clipboardData) {
			e.preventDefault();
			e.stopPropagation();
		}

		this.classList.remove('error');
		this.value = '';

		invoke('workshop_download', { ids: ids.map(id => parseInt(id)) });

		playSound('success');
	}
	function checkEmptyInput() {
		if (this.value.length === 0)
			this.classList.remove('error');
	}

	function showFocusTip() {
		this.setAttribute('placeholder', $_('download-input-tip'));
	}
	function hideFocusTip() {
		this.setAttribute('placeholder', $_('download-input'));
		this.classList.remove('error');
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

	listen('DownloadStarted', ({ payload: transaction_id }) => {
		pushTransaction(JOB_TYPE_DOWNLOAD, [new Transaction(transaction_id)]);
	});

	function browseVPK() {
		dialog.open({
			multiple: true,
			filters: [{
				name: $_('vpk_type_name'),
				extensions: ['vpk']
			}]
		}).then(files => {
			if (files && files.length > 0) {
				invoke('downloader_extract_vpks', { paths: files });
			}
		});
	}

	function removeAll(jobs) {
		while (jobs.length > 0) {
			const job = jobs[0];
			if (job.transaction.finished) {
				job.transaction.emit({ cancelled: true });
			} else {
				job.transaction.cancel();
			}
		}
	}

	let jobsToRemove = null;
	function cancelRemoveAll() {
		jobsToRemove = null;
	}
	function confirmRemoveAll() {
		removeAll(jobsToRemove);
		jobsToRemove = null;
	}

	function openAll() {
		for (let i = 0; i < extractingJobs.length; i++) {
			const job = extractingJobs[i];
			if (job.path) {
				invoke('open', { path: job.path });
			}
		}
	}

	$: {
		downloaderJobs.set(extractingWorkers + downloadingWorkers);
	}
</script>

<main class="hide-scroll">
	<div id="top-controls">
		<button type="button" class="btn icon-only" aria-label={$_('bulk_extract_vpks')} on:click={browseVPK} use:tippyFollow={$_('bulk_extract_vpks')}>
			<Folder size="1.2rem"/>
		</button>
		<div id="download-input-container">
			<input type="text" id="download-input" dir="ltr" placeholder={$_('download-input')} on:paste={parseInput} on:change={parseInput} on:input={checkEmptyInput} on:focus={showFocusTip} on:blur={hideFocusTip}/>
			<LinkChain size="1rem"/>
		</div>
	</div>

	<div id="layout">
		<div id="downloading">
			<h2>
				<CloudDownload size="2rem"/>
				{$_('downloading')}
				{#if downloadingWorkers > 0}
					<img src="/img/dog.gif" class="working"/>
				{/if}
			</h2>
			<div class="table hide-scroll panel">
				<table class:idle={downloadingJobs.length === 0}>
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
						{#if downloadingJobs.length === 0}
							<tr class="idle">
								<td colspan="5">
									<div>
										<div><img src="/img/dog_sleep.gif"/></div>
										<div>{$_('waiting')}</div>
										<!--<div class="tip">{$_('downloading_tip')}</div>-->
										<a class="btn" href="https://steamcommunity.com/app/550/workshop/" target="_blank">{$_('open_workshop')}</a>
									</div>
								</td>
							</tr>
						{:else}
							{#each downloadingJobs as job}
								{#if job.transaction.progress > 0 && job.transaction.progress < 100}
									<DownloaderJob {job}/>
								{/if}
							{/each}
							{#each downloadingJobs as job}
								{#if job.transaction.progress <= 0 && !('error' in job.transaction)}
									<DownloaderJob {job}/>
								{/if}
							{/each}
							{#each downloadingJobs as job}
								{#if 'error' in job.transaction}
									<DownloaderJob {job}/>
								{/if}
							{/each}
						{/if}
					</tbody>
				</table>
			</div>
			<div class="buttons">
				<button type="button" class="btn" disabled={downloadingJobs.length === 0} on:click={() => jobsToRemove = downloadingJobs}>{$_('remove_all')}</button>
			</div>
		</div>

		<div id="extracting">
			<h2>
				<FolderAdd size="2rem"/>
				{$_('extracting')}
				{#if extractingWorkers > 0}
					<img src="/img/dog.gif" class="working"/>
				{/if}
			</h2>
			<div class="table hide-scroll panel">
				<table class:idle={extractingJobs.length === 0}>
					<thead>
						<tr>
							<th class="controls"><Cross size="1rem"/><LinkChain size="1rem"/></th>
							<th class="details">{$_('addon')}</th>
							<th class="speed">{$_('speed')}</th>
							<th class="total">{$_('total_filesize')}</th>
							<th class="progress">{$_('progress')}</th>
						</tr>
					</thead>
					<tbody>
						{#if extractingJobs.length === 0}
							<tr class="idle" rowspan="2">
								<td colspan="5">
									<div>
										<div><img src="/img/dog_sleep.gif"/></div>
										<div>{$_('waiting')}</div>
										<!--<div class="tip">{$_('extraction_tip')}</div>-->
										<button type="button" class="btn" on:click={openDestination}>{$_('set_destination')}</button>
									</div>
								</td>
							</tr>
						{:else}
							{#each extractingJobs as job}
								{#if job.transaction.progress > 0 && job.transaction.progress < 100}
									<DownloaderJob {job}/>
								{/if}
							{/each}
							{#each extractingJobs as job}
								{#if job.transaction.progress <= 0 && !('error' in job.transaction)}
									<DownloaderJob {job}/>
								{/if}
							{/each}
							{#each extractingJobs as job}
								{#if job.transaction.progress >= 100 || 'error' in job.transaction}
									<DownloaderJob {job}/>
								{/if}
							{/each}
						{/if}
					</tbody>
				</table>
			</div>
			<div class="buttons">
				<button type="button" class="btn" disabled={extractingJobs.length === 0} on:click={() => jobsToRemove = extractingJobs}>{$_('remove_all')}</button>
				<button type="button" class="btn" disabled={!extractingJobs.some(job => job.path)} on:click={openAll}>{$_('open_all')}</button>
			</div>
		</div>
	</div>

	<DestinationSelect text={$_('set_destination')} active={destinationModal} callback={setDestination} cancel={cancelDestination} forceCreateFolder={true}/>

	<Modal id="confirm-remove-all" active={jobsToRemove !== null} cancel={cancelRemoveAll} padding="1.5rem">
		<div class="confirmation">
			<h2>{$_('remove_all')}</h2>
			<p>{$_('remove_all_warning')}</p>
			<div class="buttons">
				<button type="button" class="btn" on:click={cancelRemoveAll}>{$_('cancel')}</button>
				<button type="button" class="btn danger" on:click={confirmRemoveAll}>{$_('remove_all')}</button>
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
		position: relative;
		flex: 1;
		height: 100%;
		flex-basis: 0;
	}
	#layout .table table {
		width: 100%;
		border-collapse: collapse;
	}
	#layout .table table.idle {
		height: 100%;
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
	#layout .idle > td {
		padding: var(--space-5);
		max-width: 0;
	}
	#layout .idle > td > div {
		margin: auto;
		width: max-content;
		height: max-content;
		text-align: center;
		line-height: 1.6;
		color: var(--text-secondary);
		max-width: min(calc(100% - 2rem), 16rem);
	}
	#layout .idle .btn {
		margin-top: var(--space-3);
	}
	#layout .working {
		margin-inline-start: var(--space-2);
		width: 2rem;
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
