<script lang="ts">
	import lockup from '#lib/assets/stella-lockup.png';
	import mark from '#lib/assets/stella-mark.png';

	interface Props {
		variant?: 'lockup' | 'mark';
		height?: number;
	}
	let { variant = 'lockup', height = 32 }: Props = $props();
</script>

{#if variant === 'lockup'}
	<img src={lockup} alt="Stella" style:height="{height}px" draggable="false" />
{:else}
	<img src={mark} alt="Stella" style:height="{height}px" style:width="{height}px" draggable="false" />
{/if}

<style>
	img {
		display: block;
		width: auto;
		max-width: 100%;
		/* Keep the logo's own proportions; parents decide alignment. */
		flex: none;
		object-fit: contain;
	}
</style>
