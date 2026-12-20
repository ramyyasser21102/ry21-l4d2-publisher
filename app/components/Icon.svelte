<script>
	export let svg;
	export let size = 24;
	export let id = null;
	let className = '';
	export { className as class };

	$: [, viewBox, shapes] = svg.match(/viewBox="([^"]+)"[^>]*>(.*)<\/svg>/s);
</script>

<svg {id} class="icon {className}" width={size} height={size} {viewBox} fill="currentColor" aria-hidden="true">{@html shapes}</svg>
