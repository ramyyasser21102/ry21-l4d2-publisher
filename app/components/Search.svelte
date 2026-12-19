<script>
	import { _ } from 'svelte-i18n';
	import { Search, Cross } from 'akar-icons-svelte';
	import { invoke } from '@tauri-apps/api/core';
	import { Transaction } from '../transactions';
	import Loading from './Loading.svelte';
	import { Steam } from '../steam';
	import { clickOnEnter } from '../keyboard';
	import AddonThumbnail from './AddonThumbnail.svelte';
	import PreviewVPK from './PreviewVPK.svelte';
	import PreparePublish from './PreparePublish.svelte';
	import { writable } from 'svelte/store';

	function getRandomInt(min, max) {
		return Math.floor(Math.random() * (max - min + 1)) + min;
	}

	let prevSalt;
	function getSalt() {
		while (true) {
			const salt = getRandomInt(0, 0xffffffff);
			if (salt != prevSalt) {
				prevSalt = salt;
				return salt;
			}
		}
	}

	let searchResults = [];
	let hasMoreResults = false;
	let isLoading = false;
	let isSearching = false;
	let searchInput;
	function updateSearch() {
		var query = this.value.trim();
		if (query.length === 0) {
			searchResults = [];
			isLoading = false;
			isSearching = false;
		} else {
			const steamLink = query.match(/https?:\/\/(?:www\.)?steamcommunity\.com\/sharedfiles\/filedetails\/.*?[?&]id=(\d+)/i);
			if (steamLink) {
				query = steamLink[1];
			}

			invoke('search', { salt: getSalt(), query });
			if (!isSearching) isLoading = true;
			isSearching = true;
		}
	}

	function clearSearch() {
		searchInput.value = '';
		searchInput.focus();
		searchResults = [];
		isLoading = false;
		isSearching = false;
	}

	invoke('search_channel').then(transaction_id => {
		const transaction = new Transaction(transaction_id);
		transaction.listen(event => {
			if (event.stream) {
				const [salt, [results, hasMore]] = event.data;
				if (salt !== prevSalt) return;
				hasMoreResults = hasMore;
				searchResults = results;
				isLoading = false;
			}
		});
	});

	function openResult(result) {
		switch(result.source) {
			case 'installed_addons': {
				previewVPK(
					result.association[1] ? Steam.getWorkshopAddon(result.association[1]) : null,
					result.association[0] ? Steam.getAddon(result.association[0]).then(addon => addon.installed) : null
				);
				break;
			}

			case 'my_workshop': {
				editPublishedAddon(
					Steam.getWorkshopAddon(result.association)
				);
				break;
			}
		}
	}

	let previewingVPK = false;
	const promises = writable([new Promise(() => {}), new Promise(() => {})]);
	function previewVPK(workshop, installed) {
		previewingVPK = true;
		$promises = [workshop, installed];
	}

	let updatingAddon = writable(null);
	let preparePublish = writable(false);

	async function editPublishedAddon(addon) {
		const addonAwaited = await addon;
		if (addonAwaited != $updatingAddon) {
			$updatingAddon = addonAwaited;
		}
		$preparePublish = !$preparePublish;
	}
</script>

<PreviewVPK active={previewingVPK} {promises} cancel={() => previewingVPK = false}/>

<PreparePublish {preparePublish} {updatingAddon}/>

<main class:results={searchResults.length > 0}>
	<div id="input-container">
		<input type="text" id="search" dir="auto" placeholder={$_('search')} on:input={updateSearch} on:paste={updateSearch} on:change={updateSearch} on:keydown={updateSearch} bind:this={searchInput}/>
		{#if isSearching}
			<button type="button" id="cancel-search" aria-label={$_('cancel')} on:click={clearSearch}><Cross size="1rem"/></button>
		{:else}
			<Search id="search-icon" size="1rem"/>
		{/if}
	</div>
	<div id="search-results" class="hide-scroll" class:loading={isLoading}>
		{#if isLoading}
			<Loading size="1.5rem"/>
		{:else if searchResults.length > 0}
			{#each searchResults as result}
				<div class="result" role="button" tabindex="0" on:keydown={clickOnEnter} on:click={() => openResult(result[1])}>
					{#if result[1].source === 'my_workshop'}
						{#await Steam.getWorkshopAddon(result[1].association)}
							<span class="image"><Loading/></span>
						{:then workshop}
							{#if workshop.dead}
								<span class="image"><AddonThumbnail/></span>
							{:else}
								<span class="image"><AddonThumbnail src={workshop.previewUrl}/></span>
							{/if}
						{:catch}
							<span class="image"><AddonThumbnail/></span>
						{/await}
					{:else if result[1].source === 'installed_addons'}
						{#if result[1].association[1]}
							{#await Steam.getWorkshopAddon(result[1].association[1])}
								<span class="image"><Loading/></span>
							{:then workshop}
								{#if workshop.dead}
									<span class="image"><AddonThumbnail/></span>
								{:else}
									<span class="image"><AddonThumbnail src={workshop.previewUrl}/></span>
								{/if}
							{:catch}
								<span class="image"><AddonThumbnail/></span>
							{/await}
						{:else}
							<span class="image"><AddonThumbnail/></span>
						{/if}
					{:else}
						<span class="image"><AddonThumbnail/></span>
					{/if}
					<div class="label">
						<div>
							{#if result[1] && result[1].source === 'installed_addons' && result[1].association[1]}
								{#await Steam.getWorkshopAddon(result[1].association[1])}
									<bdi>{result[0]}</bdi>
								{:then workshop}
									{#if workshop.dead}
										<bdi>{result[0]}</bdi>
									{:else}
										<bdi>{workshop.title}</bdi>
									{/if}
								{:catch}
									<bdi>{result[0]}</bdi>
								{/await}
							{:else}
								<bdi>{result[0]}</bdi>
							{/if}
							{#if result[1] && result[1].source === 'my_workshop'}
								<a class="association" dir="ltr" target="_blank" href="https://steamcommunity.com/sharedfiles/filedetails/?id={result[1].association}">https://steamcommunity.com/sharedfiles/filedetails/?id={result[1].association}</a>
							{:else}
								<div class="association" dir="ltr">{result[1].association[0]}</div>
							{/if}
						</div>
					</div>
					{#if result[1]}
						<div class="source">{$_(result[1].source)}</div>
					{/if}
				</div>
			{/each}
			<!-- TODO
			{#if hasMoreResults}
				<div class="show-more">{$_('show_more')}</div>
			{/if}
			-->
		{/if}
	</div>
</main>

<style>
	main {
		position: relative;
		flex: 1;
		margin: var(--space-4);

		display: flex;
		align-items: center;
		justify-content: center;
	}
	main > div {
		position: relative;
		width: 60%;
		min-width: min(500px, 100%);
		max-width: 100%;
	}
	#search {
		padding-inline: 2.5rem;
	}
	main :global(#search-icon), #cancel-search {
		position: absolute;
		top: 0;
		bottom: 0;
		inset-inline-start: .8rem;
		margin: auto 0;
		color: var(--text-muted);
	}
	main :global(#search-icon) {
		pointer-events: none;
	}
	#cancel-search {
		display: flex;
		align-items: center;
		height: 24px;
	}
	#cancel-search:hover {
		color: var(--text);
	}
	#input-container {
		z-index: 2;
	}

	main:focus-within > #search-results, #search-results:active {
		visibility: visible;
		opacity: 1;
	}
	main > #search-results {
		position: absolute;
		top: calc(100% + var(--space-1));
		background: var(--surface);
		box-shadow: var(--shadow);
		z-index: 1;
		max-height: calc(100vh - 70px - 1rem);
		border-radius: var(--radius-md);
		visibility: hidden;
		opacity: 0;
	}
	main.results > #search-results, main > #search-results.loading {
		border: 1px solid var(--border-strong);
	}
	main > #search-results .result {
		display: flex;
		align-items: center;
		padding: var(--space-2) var(--space-3);
		cursor: pointer;
		transition: background-color .1s;
	}
	main > #search-results .result:not(:last-child) {
		border-bottom: 1px solid var(--border);
	}
	main > #search-results .result:focus-visible {
		outline-offset: -2px;
	}
	main > #search-results .result:hover {
		background-color: var(--surface-hover);
	}
	main > #search-results .result > .label {
		flex: 1;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	main > #search-results .result > .source {
		margin-inline-start: var(--space-2);
		color: var(--text-secondary);
		font-size: .85em;
	}

	#search-results.loading {
		padding: var(--space-4);
	}

	#search-results .label bdi {
		display: block;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	#search-results .association {
		display: block;
		color: var(--text-secondary);
		font-family: var(--font-mono);
		font-size: .75em;
		margin-top: var(--space-1);
		overflow: hidden;
		text-overflow: ellipsis;
	}
	:global([dir='rtl']) #search-results .label bdi,
	:global([dir='rtl']) #search-results .association {
		text-align: right;
	}
	#search-results a.association:hover {
		color: var(--accent);
	}

	#search-results .image {
		display: flex;
		flex: none;
		justify-content: center;
		align-items: center;
		height: 40px;
		width: 40px;
		margin-inline-end: var(--space-3);
	}
</style>
