<script lang="ts">
	import type { Snippet } from 'svelte';
	interface Props {
		tone?: 'neutral' | 'success' | 'warning' | 'danger' | 'brand';
		children: Snippet;
	}
	let { tone = 'neutral', children }: Props = $props();
</script>

<span class="badge {tone}">{@render children()}</span>

<style>
	.badge {
		display: inline-flex;
		align-items: center;
		height: 20px;
		padding: 0 8px;
		border-radius: var(--radius-full);
		font-size: var(--text-xs);
		font-weight: var(--weight-semibold);
		white-space: nowrap;
	}
	.neutral {
		background: var(--gray-100);
		color: var(--gray-600);
	}
	.success {
		background: var(--success-50);
		color: var(--success-600);
	}
	.warning {
		background: var(--warning-50);
		color: var(--warning-600);
	}
	.danger {
		background: var(--danger-50);
		color: var(--danger-600);
	}
	.brand {
		background: var(--lime-200);
		color: var(--green-900);
	}
</style>
