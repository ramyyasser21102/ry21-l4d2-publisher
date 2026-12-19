<script>
	import Addon from "./Addon.svelte";
	import { _ } from "svelte-i18n";
	import { formatNumber, translateError } from "../i18n";
	import Dead from "./Dead.svelte";
	import Loading from "./Loading.svelte";

	export let next = null;
	export let onClick = null;
	export let onNewAddonClick = null;

	// If provided, addons are shown one page at a time with page buttons instead of infinite scrolling
	export let getPage = null;
	let currentPage = 1;
	let pageSize = 0;
	$: pageCount = pageSize ? Math.ceil(total / pageSize) : 1;

	let loading = true;
	let total = 0;
	let addons = [];
	let firstPage;
	function fetchNext() {
		loading = true;

		let promise = (getPage ? getPage(currentPage) : next()).then(([fetchedTotal, fetchedAddons]) => {

			loading = false;

			if (getPage) {
				addons = fetchedAddons;
				if (!pageSize) pageSize = fetchedAddons.length;
			} else {
				addons = addons.concat(fetchedAddons);
			}
			total = fetchedTotal;

		});
		promise.catch(() => loading = false);

		if (!firstPage || getPage) firstPage = promise;
	}
	fetchNext();

	function goToPage(page) {
		if (loading || page === currentPage) return;
		currentPage = page;
		scroller.scrollTop = 0;
		fetchNext();
	}

	let scroller;
	function infiniScroll() {
		if (!scroller || loading || getPage) return;
		if (scroller.offsetHeight + scroller.scrollTop >= scroller.scrollHeight * .9 && addons.length < total) {
			fetchNext();
		}
	}
</script>

<main class="hide-scroll" on:scroll={infiniScroll} bind:this={scroller}>
	{#if addons.length !== 0 && total !== 0 && addons.length !== total}
		<h2 id="amount">
			<span>{$_('showing_num_addons', { values: { num: formatNumber(addons.length), total: formatNumber(total) }})}</span>
		</h2>
	{/if}

	{#if onNewAddonClick}
		<div id="grid">
			<Addon newAddon={true} onClick={onNewAddonClick}/>
			{#each addons as addon (addon)}
				<Addon {onClick} workshopData={addon.workshop ? Promise.resolve(addon.workshop) : null} installedData={addon.installed ? Promise.resolve(addon.installed) : null}/>
			{/each}
			{#await firstPage}
				<Loading size="2rem"/>
			{:catch reason}
				<Dead size="2rem"/>
				<div id="error">{translateError(String(reason))}</div>
			{/await}
		</div>
	{:else}
		{#await firstPage}
			<Loading size="2rem"/>
		{:then}
			{#if addons.length === 0}
				<Dead size="2rem"/>
				<div id="error">{$_('ERR_NO_ADDONS_FOUND')}</div>
			{:else}
				<div id="grid">
					{#each addons as addon (addon)}
						<Addon {onClick} workshopData={addon.workshop ? Promise.resolve(addon.workshop) : null} installedData={addon.installed ? Promise.resolve(addon.installed) : null}/>
					{/each}
				</div>
			{/if}
		{:catch reason}
			<Dead size="2rem"/>
			<div id="error">{translateError(String(reason))}</div>
		{/await}
	{/if}

	{#if getPage && pageCount > 1}
		<div id="pages">
			{#each { length: pageCount } as _page, i}
				<button type="button" class="btn" class:primary={i + 1 === currentPage} aria-current={i + 1 === currentPage ? 'page' : undefined} disabled={loading} on:click={() => goToPage(i + 1)}>{i + 1}</button>
			{/each}
		</div>
	{/if}
</main>

<style>
	main {
		flex: 1;
		overflow: auto;
		position: relative;
		padding: var(--space-5);
		height: 100%;
	}
	main > h2 {
		margin-top: 0;
		margin-bottom: var(--space-4);
	}
	main #grid {
		position: relative;
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
		grid-auto-flow: dense;
		grid-gap: var(--space-3);
	}
	main > :global(svg) {
		position: absolute;
		top: 1.5rem !important;
		bottom: auto !important;
		color: var(--text-muted);
	}
	#pages {
		display: flex;
		flex-wrap: wrap;
		justify-content: center;
		gap: var(--space-2);
		margin-top: var(--space-5);
	}
	#pages button {
		min-width: 34px;
		padding: var(--space-1) var(--space-2);
	}
	#error {
		position: absolute;
		margin: auto;
		top: 4.5rem;
		text-align: center;
		padding: 0 var(--space-5);
		left: 0;
		right: 0;
		color: var(--text-secondary);
	}
</style>
