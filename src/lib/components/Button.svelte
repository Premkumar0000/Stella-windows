<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLButtonAttributes } from 'svelte/elements';

	interface Props extends HTMLButtonAttributes {
		variant?: 'primary' | 'secondary' | 'ghost' | 'danger';
		size?: 'sm' | 'md' | 'lg';
		loading?: boolean;
		full?: boolean;
		children: Snippet;
	}
	let {
		variant = 'primary',
		size = 'md',
		loading = false,
		full = false,
		type = 'button',
		disabled,
		children,
		...rest
	}: Props = $props();
</script>

<button
	{type}
	class="btn {variant} {size}"
	class:full
	disabled={disabled || loading}
	aria-busy={loading || undefined}
	{...rest}
>
	{#if loading}<span class="spinner" aria-hidden="true"></span>{/if}
	{@render children()}
</button>

<style>
	.btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: var(--space-2);
		height: var(--control-height);
		padding: 0 var(--space-4);
		border: 1px solid transparent;
		border-radius: var(--radius-md);
		font-weight: var(--weight-semibold);
		font-size: var(--text-base);
		cursor: pointer;
		white-space: nowrap;
		transition:
			background var(--duration-fast) var(--ease),
			border-color var(--duration-fast) var(--ease);
	}
	.sm {
		height: 30px;
		padding: 0 var(--space-3);
		font-size: var(--text-sm);
	}
	.lg {
		height: 44px;
		padding: 0 var(--space-6);
		font-size: var(--text-md);
	}
	.full {
		width: 100%;
	}
	.primary {
		background: var(--color-primary);
		color: var(--color-primary-text);
	}
	.primary:hover:not(:disabled) {
		background: var(--color-primary-hover);
	}
	.secondary {
		background: var(--color-surface);
		color: var(--color-text);
		border-color: var(--color-border-strong);
	}
	.secondary:hover:not(:disabled) {
		background: var(--gray-50);
	}
	.ghost {
		background: transparent;
		color: var(--color-text-muted);
	}
	.ghost:hover:not(:disabled) {
		background: var(--gray-100);
		color: var(--color-text);
	}
	.danger {
		background: var(--danger-600);
		color: #fff;
	}
	.btn:disabled {
		opacity: 0.55;
		cursor: not-allowed;
	}
	.spinner {
		width: 14px;
		height: 14px;
		border: 2px solid currentColor;
		border-right-color: transparent;
		border-radius: 50%;
		animation: spin 0.7s linear infinite;
	}
	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}
</style>
