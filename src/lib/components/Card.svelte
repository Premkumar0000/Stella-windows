<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		title?: string;
		padded?: boolean;
		actions?: Snippet;
		children: Snippet;
	}
	let { title, padded = true, actions, children }: Props = $props();
</script>

<section class="card" class:padded>
	{#if title || actions}
		<header>
			{#if title}<h3>{title}</h3>{/if}
			{#if actions}<div class="actions">{@render actions()}</div>{/if}
		</header>
	{/if}
	{@render children()}
</section>

<style>
	.card {
		background: var(--color-surface);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-lg);
		box-shadow: var(--shadow-sm);
	}
	.padded {
		padding: var(--space-5);
	}
	header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		margin-bottom: var(--space-4);
	}
	.actions {
		display: flex;
		gap: var(--space-2);
	}
</style>
