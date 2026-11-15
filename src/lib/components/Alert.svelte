<script lang="ts">
	import type { Snippet } from 'svelte';
	import Icon from './Icon.svelte';

	interface Props {
		tone?: 'info' | 'success' | 'warning' | 'danger';
		title?: string;
		children: Snippet;
	}
	let { tone = 'info', title, children }: Props = $props();
	const icon = $derived(tone === 'success' ? 'check' : tone === 'info' ? 'info' : 'alert');
</script>

<div class="alert {tone}" role={tone === 'danger' ? 'alert' : 'status'}>
	<Icon name={icon} />
	<div>
		{#if title}<p class="title">{title}</p>{/if}
		<div class="body">{@render children()}</div>
	</div>
</div>

<style>
	.alert {
		display: flex;
		gap: var(--space-3);
		padding: var(--space-3) var(--space-4);
		border-radius: var(--radius-md);
		border: 1px solid;
		font-size: var(--text-sm);
		align-items: flex-start;
	}
	.alert :global(svg) {
		flex: none;
		margin-top: 1px;
	}
	.title {
		font-weight: var(--weight-semibold);
	}
	.info {
		background: var(--info-50);
		border-color: color-mix(in srgb, var(--info-600) 25%, transparent);
		color: var(--info-600);
	}
	.success {
		background: var(--success-50);
		border-color: color-mix(in srgb, var(--success-600) 25%, transparent);
		color: var(--success-600);
	}
	.warning {
		background: var(--warning-50);
		border-color: color-mix(in srgb, var(--warning-600) 25%, transparent);
		color: var(--warning-600);
	}
	.danger {
		background: var(--danger-50);
		border-color: color-mix(in srgb, var(--danger-600) 25%, transparent);
		color: var(--danger-600);
	}
	.body {
		color: var(--gray-700);
	}
</style>
