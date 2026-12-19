<script>
	import { writable } from 'svelte/store';
	import { Steam, installedAddonsRefreshes } from '../steam';
	import AddonScroller from '../components/AddonScroller.svelte';
	import PreviewVPK from '../components/PreviewVPK.svelte';

	let page = 0;
	$: if ($installedAddonsRefreshes) page = 0;
	function next() {
		return Steam.getInstalledAddons(++page);
	}

	let previewingVPK = false;
	const promises = writable([new Promise(() => {}), new Promise(() => {})]);
	function onClick(_, workshop, installed) {
		previewingVPK = true;
		$promises = [workshop, installed];
	}
</script>

{#key $installedAddonsRefreshes}
	<AddonScroller next={next} {onClick}/>
{/key}

<PreviewVPK active={previewingVPK} {promises} cancel={() => previewingVPK = false}/>
