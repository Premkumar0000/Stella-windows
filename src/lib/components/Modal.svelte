<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		open: boolean;
		title: string;
		width?: number;
		onclose: () => void;
		children: Snippet;
		footer?: Snippet;
	}
	let { open, title, width = 560, onclose, children, footer }: Props = $props();
	let dialog: HTMLDialogElement | undefined = $state();

	$effect(() => {
		if (!dialog) return;
		if (open && !dialog.open) dialog.showModal();
		if (!open && dialog.open) dialog.close();
	});
</script>

<dialog bind:this={dialog} style:width="min({width}px, calc(100vw - 48px))" onclose={onclose} aria-labelledby="modal-title">
	{#if open}
		<header>
			<h2 id="modal-title">{title}</h2>
			<button class="x" type="button" aria-label="Close" onclick={onclose}>×</button>
		</header>
		<div class="body">{@render children()}</div>
		{#if footer}<footer>{@render footer()}</footer>{/if}
	{/if}
</dialog>

<style>
	dialog {
		border: none;
		border-radius: var(--radius-lg);
		padding: 0;
		box-shadow: var(--shadow-lg);
		max-height: calc(100vh - 48px);
		color: var(--color-text);
	}
	dialog::backdrop {
		background: rgb(3 42 31 / 0.35);
	}
	header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: var(--space-4) var(--space-5);
		border-bottom: 1px solid var(--color-border);
		position: sticky;
		top: 0;
		background: var(--color-surface);
		z-index: 1;
	}
	h2 {
		font-size: var(--text-md);
	}
	.x {
		border: 0;
		background: none;
		font-size: 22px;
		line-height: 1;
		cursor: pointer;
		color: var(--color-text-muted);
		padding: 4px 8px;
		border-radius: var(--radius-sm);
	}
	.x:hover {
		background: var(--gray-100);
	}
	.body {
		padding: var(--space-5);
	}
	footer {
		display: flex;
		justify-content: flex-end;
		gap: var(--space-2);
		padding: var(--space-4) var(--space-5);
		border-top: 1px solid var(--color-border);
		position: sticky;
		bottom: 0;
		background: var(--color-surface);
	}
</style>
