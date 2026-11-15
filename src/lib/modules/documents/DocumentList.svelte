<script lang="ts">
	import { goto } from '$app/navigation';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import Button from '#lib/components/Button.svelte';
	import Badge from '#lib/components/Badge.svelte';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import { errorMessage } from '#lib/services/ipc.ts';
	import Pager from '#lib/components/Pager.svelte';
	import { formatIsoDate, formatPaise } from '#lib/format/money.ts';
	import type { DocRow, DocType } from '#lib/types/api.ts';
	import { listDocuments } from './api.ts';
	import { KINDS } from './kinds.ts';

	interface Props {
		docType: DocType;
		canCreate: boolean;
	}
	let { docType, canCreate }: Props = $props();
	const kind = $derived(KINDS[docType]);

	let search = $state('');
	let rows = $state<DocRow[]>([]);
	let error = $state<string | null>(null);
	let loaded = $state(false);
	let timer: ReturnType<typeof setTimeout> | undefined;
	const PAGE = 50;
	let page = $state(0);
	let hasMore = $state(false);


	async function load() {
		try {
			const r = await listDocuments(docType, search, null, null, page * PAGE, PAGE + 1);
			hasMore = r.length > PAGE;
			rows = r.slice(0, PAGE);
			error = null;
		} catch (e) {
			error = errorMessage(e);
		} finally {
			loaded = true;
		}
	}
	$effect(() => {
		void docType;
		search = '';
		page = 0;
		loaded = false;
		void load();
	});

	const total = $derived(rows.filter((r) => r.status === 'issued').reduce((s, r) => s + r.grandTotal, 0));
	const due = $derived(rows.reduce((s, r) => s + r.balance, 0));
</script>

{#if error}<Alert tone="danger">{error}</Alert>{/if}
<section class="card">
	<div class="tools">
		<SearchInput bind:value={search} placeholder="Search number, party or reference" oninput={() => { clearTimeout(timer); timer = setTimeout(() => { page = 0; void load(); }, 150); }} />
		<div class="sums">
			{#if rows.length > 0}
				<span>This page: <strong class="num">{formatPaise(total)}</strong></span>
				{#if kind.payable}<span>Due: <strong class="num due">{formatPaise(due)}</strong></span>{/if}
			{/if}
			{#if canCreate}<Button size="sm" onclick={() => goto(`/documents/new?type=${docType}`)}>+ New {kind.label.toLowerCase()}</Button>{/if}
		</div>
	</div>
	{#if loaded && rows.length === 0}
		<EmptyState icon={kind.side === 'sale' ? 'sales' : 'purchases'} title={search ? 'Nothing matches' : `No ${kind.plural.toLowerCase()} yet`}>
			{#if !search && canCreate}<Button onclick={() => goto(`/documents/new?type=${docType}`)}>Create {kind.label.toLowerCase()}</Button>{/if}
		</EmptyState>
	{:else}
		<table>
			<thead>
				<tr>
					<th>Date</th><th>Number</th><th>{kind.partyLabel}</th>
					{#if kind.refLabel}<th>Ref.</th>{/if}
					<th class="r">Total</th>
					{#if kind.payable}<th class="r">Balance</th>{/if}
					<th>Status</th>
				</tr>
			</thead>
			<tbody>
				{#each rows as r (r.id)}
					<tr onclick={() => goto(`/documents/${r.id}`)}>
						<td>{formatIsoDate(r.docDate)}</td>
						<td><a href="/documents/{r.id}">#{r.docNumber}</a></td>
						<td>{r.partyName}</td>
						{#if kind.refLabel}<td class="muted">{r.refNumber ?? ''}</td>{/if}
						<td class="r num">{formatPaise(r.grandTotal)}</td>
						{#if kind.payable}<td class="r num">{r.balance ? formatPaise(r.balance) : '—'}</td>{/if}
						<td>
							{#if r.status === 'cancelled'}<Badge tone="danger">Cancelled</Badge>
							{:else if kind.payable && r.balance === 0}<Badge tone="success">Paid</Badge>
							{:else if kind.payable && r.paid > 0}<Badge tone="warning">Partly paid</Badge>
							{:else if kind.payable}<Badge>Unpaid</Badge>
							{:else if r.convertedTo}<Badge tone="brand">Converted → #{r.convertedTo}</Badge>
							{:else}<Badge>Open</Badge>{/if}
						</td>
					</tr>
				{/each}
			</tbody>
		</table>
		<Pager {page} pageSize={PAGE} shown={rows.length} {hasMore} onchange={(p) => { page = p; void load(); }} />
	{/if}
</section>

<style>
	.card {
		background: var(--color-surface);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-lg);
		overflow: hidden;
	}
	.tools {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-4);
		padding: var(--space-3);
		border-bottom: 1px solid var(--color-border);
	}
	.tools :global(.search) {
		width: 340px;
	}
	.sums {
		display: flex;
		align-items: center;
		gap: var(--space-5);
		font-size: var(--text-sm);
		color: var(--color-text-muted);
	}
	.due {
		color: var(--warning-600);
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
	tbody tr {
		cursor: pointer;
	}
	tbody tr:hover {
		background: var(--gray-50);
	}
	.r {
		text-align: right;
	}
	.muted {
		color: var(--color-text-muted);
	}
	a {
		text-decoration: none;
		font-weight: var(--weight-medium);
	}
</style>
