<script lang="ts">
	interface Props {
		page: number;
		pageSize: number;
		shown: number;
		hasMore: boolean;
		/** Known total (client-side pagination); omit when the server pages. */
		total?: number;
		onchange: (page: number) => void;
	}
	let { page, pageSize, shown, hasMore, total, onchange }: Props = $props();
	const from = $derived(shown === 0 ? 0 : page * pageSize + 1);
	const to = $derived(page * pageSize + shown);
	const pages = $derived(total !== undefined ? Math.max(1, Math.ceil(total / pageSize)) : null);
</script>

{#if page > 0 || hasMore}
	<nav class="pager" aria-label="Pages">
		<span class="info">
			{from}–{to}{#if total !== undefined} of {total}{/if}
		</span>
		<div class="btns">
			<button type="button" disabled={page === 0} onclick={() => onchange(0)} aria-label="First page">«</button>
			<button type="button" disabled={page === 0} onclick={() => onchange(page - 1)}>‹ Previous</button>
			<span class="pg">Page {page + 1}{#if pages} of {pages}{/if}</span>
			<button type="button" disabled={!hasMore} onclick={() => onchange(page + 1)}>Next ›</button>
			{#if pages}<button type="button" disabled={!hasMore} onclick={() => onchange(pages - 1)} aria-label="Last page">»</button>{/if}
		</div>
	</nav>
{/if}

<style>
	.pager {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		padding: var(--space-3) var(--space-4);
		border-top: 1px solid var(--color-border);
		font-size: var(--text-sm);
		color: var(--color-text-muted);
	}
	.btns {
		display: flex;
		align-items: center;
		gap: var(--space-1);
	}
	button {
		height: 30px;
		padding: 0 var(--space-3);
		border: 1px solid var(--color-border-strong);
		border-radius: var(--radius-md);
		background: var(--color-surface);
		color: var(--color-text);
		cursor: pointer;
		font-size: var(--text-sm);
	}
	button:hover:not(:disabled) {
		background: var(--gray-50);
	}
	button:disabled {
		opacity: 0.45;
		cursor: default;
	}
	.pg {
		padding: 0 var(--space-2);
	}
</style>
