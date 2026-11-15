<script lang="ts">
	import Icon, { type IconName } from './Icon.svelte';

	interface Props {
		label: string;
		value: string | null;
		icon: IconName;
		hint?: string;
		emphasis?: boolean;
	}
	let { label, value, icon, hint, emphasis = false }: Props = $props();
</script>

<div class="stat" class:emphasis>
	<div class="top">
		<span class="label">{label}</span>
		<span class="icon"><Icon name={icon} size={16} /></span>
	</div>
	{#if value === null}
		<p class="value hidden" title="You don't have permission to see this figure">Hidden</p>
	{:else}
		<p class="value num selectable">{value}</p>
	{/if}
	{#if hint}<p class="hint">{hint}</p>{/if}
</div>

<style>
	.stat {
		background: var(--color-surface);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-lg);
		padding: var(--space-4) var(--space-5);
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
		min-width: 0;
	}
	.emphasis {
		background: var(--lime-50);
		border-color: color-mix(in srgb, var(--lime-500) 35%, transparent);
	}
	.top {
		display: flex;
		align-items: center;
		justify-content: space-between;
	}
	.label {
		font-size: var(--text-sm);
		color: var(--color-text-muted);
		font-weight: var(--weight-medium);
	}
	.icon {
		color: var(--green-700);
		background: var(--lime-200);
		border-radius: var(--radius-sm);
		padding: 5px;
		display: inline-flex;
	}
	.value {
		font-size: var(--text-xl);
		font-weight: var(--weight-semibold);
		color: var(--gray-900);
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.value.hidden {
		color: var(--color-text-subtle);
		font-size: var(--text-md);
	}
	.hint {
		font-size: var(--text-xs);
		color: var(--color-text-subtle);
	}
</style>
