<script lang="ts">
	import EmptyState from '#lib/components/EmptyState.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import { errorMessage } from '#lib/services/ipc.ts';
	import { formatIsoDate, formatPaise } from '#lib/format/money.ts';
	import { modeLabel } from '#lib/format/labels.ts';
	import type { PaymentRow } from '#lib/types/api.ts';
	import { listPayments } from './api.ts';
	import Pager from '#lib/components/Pager.svelte';

	interface Props {
		direction: 'in' | 'out';
	}
	let { direction }: Props = $props();
	let rows = $state<PaymentRow[]>([]);
	let error = $state<string | null>(null);
	let loaded = $state(false);
	const PAGE = 50;
	let page = $state(0);
	let hasMore = $state(false);

	function load() {
		listPayments(direction, page * PAGE, PAGE + 1)
			.then((r) => {
				hasMore = r.length > PAGE;
				rows = r.slice(0, PAGE);
			})
			.catch((e) => (error = errorMessage(e)))
			.finally(() => (loaded = true));
	}
	$effect(() => {
		void direction;
		page = 0;
		loaded = false;
		load();
	});
	const total = $derived(rows.reduce((s, r) => s + r.amount, 0));
</script>

{#if error}<Alert tone="danger">{error}</Alert>{/if}
<section class="card">
	{#if loaded && rows.length === 0}
		<EmptyState icon="bank" title="No payments yet" text={direction === 'in' ? 'Record payments from a customer’s page or an invoice.' : 'Record payments from a supplier’s page or a bill.'} />
	{:else}
		<div class="head">This page: <strong class="num">{formatPaise(total)}</strong></div>
		<table>
			<thead><tr><th>Date</th><th>Receipt</th><th>Party</th><th>Mode</th><th>Reference</th><th class="r">Amount</th></tr></thead>
			<tbody>
				{#each rows as r (r.id)}
					<tr>
						<td>{formatIsoDate(r.paymentDate)}</td>
						<td>{r.receiptNumber}</td>
						<td>{r.partyName}</td>
						<td>{modeLabel(r.mode)}</td>
						<td class="muted">{r.reference ?? ''}</td>
						<td class="r num">{formatPaise(r.amount)}</td>
					</tr>
				{/each}
			</tbody>
		</table>
		<Pager {page} pageSize={PAGE} shown={rows.length} {hasMore} onchange={(p) => { page = p; load(); }} />
	{/if}
</section>

<style>
	.card {
		background: var(--color-surface);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-lg);
		overflow: hidden;
	}
	.head {
		padding: var(--space-3) var(--space-4);
		border-bottom: 1px solid var(--color-border);
		font-size: var(--text-sm);
		color: var(--color-text-muted);
		text-align: right;
	}
	table {
		width: 100%;
		border-collapse: collapse;
		font-size: var(--text-sm);
	}
	th {
		text-align: left;
		font-weight: var(--weight-medium);
		color: var(--color-text-muted);
		padding: var(--space-2) var(--space-4);
		border-bottom: 1px solid var(--color-border);
	}
	td {
		padding: var(--space-3) var(--space-4);
		border-bottom: 1px solid var(--gray-100);
	}
	.r {
		text-align: right;
	}
	.muted {
		color: var(--color-text-muted);
	}
</style>
