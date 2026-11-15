<script lang="ts">
	import type { Snippet } from 'svelte';
	import Icon, { type IconName } from './Icon.svelte';
	interface Props {
		icon: IconName;
		title: string;
		text?: string;
		children?: Snippet;
	}
	let { icon, title, text, children }: Props = $props();
</script>

<div class="empty">
	<span class="ico"><Icon name={icon} size={24} /></span>
	<p class="t">{title}</p>
	{#if text}<p class="x">{text}</p>{/if}
	{#if children}<div class="a">{@render children()}</div>{/if}
</div>

<style>
	.empty {
		display: flex;
		flex-direction: column;
		align-items: center;
		text-align: center;
		gap: var(--space-2);
		padding: var(--space-10) var(--space-6);
	}
	.ico {
		display: inline-flex;
		padding: var(--space-3);
		border-radius: var(--radius-lg);
		background: var(--lime-200);
		color: var(--green-900);
		margin-bottom: var(--space-1);
	}
	.t {
		font-weight: var(--weight-semibold);
	}
	.x {
		color: var(--color-text-muted);
		max-width: 46ch;
	}
	.a {
		margin-top: var(--space-2);
	}
</style>
