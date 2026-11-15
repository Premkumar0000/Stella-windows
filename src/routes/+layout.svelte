<script lang="ts">
	import '#lib/styles/fonts.css';
	import '#lib/styles/tokens.css';
	import '#lib/styles/base.css';
	import AppRoot from '#lib/layouts/AppRoot.svelte';

	let { children } = $props();
</script>

<AppRoot>{@render children()}</AppRoot>
