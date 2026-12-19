<script>
	import { DateTime } from "luxon";
	import { onDestroy } from "svelte";
	import { _, locale } from "svelte-i18n";
	import { formattingLocale } from "../locale.js";
	import { tippyFollow } from "../tippy.js";

	export let unix;
	export let absolute = false;
	export let elapsed = false;

	$: date = DateTime.fromSeconds(unix, { locale: formattingLocale($locale) });

	let interval;
	onDestroy(() => window.clearInterval(interval));

	let timestampStr = '';
	function updateTimestamp(date) {
		if (absolute) {
			timestampStr = date.toLocaleString(DateTime.DATETIME_FULL);
		} else if (DateTime.now() - date < 1000) {
			timestampStr = elapsed ? elapsed + 'ms' : $_('time_just_now');
		} else {
			timestampStr = date.toRelative();
		}
	}
	$: updateTimestamp(date);

	if (!absolute) {
		interval = window.setInterval(() => updateTimestamp(date), unix < 60 ? 5000 : 59000);
	}
</script>

<span class="timestamp" use:tippyFollow={!absolute && date.toLocaleString(DateTime.DATETIME_FULL)}>{timestampStr}</span>

<style>
	.timestamp {
		text-decoration: underline;
		text-underline-offset: 5px;
		text-decoration-style: dotted;
	}
</style>
