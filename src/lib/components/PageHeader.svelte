<script lang="ts">
	import type { Snippet } from 'svelte';
	interface Props {
		title: string;
		subtitle?: string;
		actions?: Snippet;
	}
	let { title, subtitle, actions }: Props = $props();
</script>

<header class="ph">
	<div>
		<h1>{title}</h1>
		{#if subtitle}<p>{subtitle}</p>{/if}
	</div>
	{#if actions}<div class="actions">{@render actions()}</div>{/if}
</header>

<style>
	.ph {
		display: flex;
		align-items: flex-end;
		justify-content: space-between;
		gap: var(--space-4);
		margin-bottom: var(--space-5);
	}
	p {
		color: var(--color-text-muted);
		margin-top: var(--space-1);
	}
	.actions {
		display: flex;
		gap: var(--space-2);
	}
</style>
