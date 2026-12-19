<script>
	const PLACEHOLDER = `/img/${AppData.game.id}/addon-placeholder.png`;

	export let src = null;

	let failedSrc = null;
	$: displayedSrc = src && src !== failedSrc ? src : PLACEHOLDER;
</script>

<img class="thumbnail" src={displayedSrc} alt="" on:load on:error={() => failedSrc = src}/>

<style>
	.thumbnail {
		display: block;
		width: 100%;
		aspect-ratio: 1;
		object-fit: contain;
	}
</style>
