<script lang="ts">
	import { onMount } from 'svelte';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import Button from '#lib/components/Button.svelte';
	import Badge from '#lib/components/Badge.svelte';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import { errorMessage } from '#lib/services/ipc.ts';
	import { formatIsoDate, formatPaise } from '#lib/format/money.ts';
	import { txnLabel } from '#lib/format/labels.ts';
	import { app } from '#lib/stores/session.svelte.ts';
	import type { Party, PartyRow, PartyTxn } from '#lib/types/api.ts';
	import PaymentDialog from '#lib/modules/documents/PaymentDialog.svelte';
	import { KINDS } from '#lib/modules/documents/kinds.ts';
	import PartyForm from './PartyForm.svelte';
	import Pager from '#lib/components/Pager.svelte';
	import { getParty, listParties, partyTransactions } from './api.ts';
	import { importCsv, saveImportTemplate } from '#lib/modules/stock/api.ts';
	let notice = $state<string | null>(null);
	let importErrors = $state<string[]>([]);
	async function doImport() {
		try {
			const r = await importCsv('parties');
			if (!r) return;
			notice = `Imported ${r.created} part${r.created === 1 ? 'y' : 'ies'}.${r.errors.length ? ` ${r.errors.length} row(s) skipped.` : ''}`;
			importErrors = r.errors;
			await load();
		} catch (e) {
			error = errorMessage(e);
		}
	}

	let search = $state('');
	let rows = $state<PartyRow[]>([]);
	let selected = $state<Party | null>(null);
	let txns = $state<PartyTxn[]>([]);
	let error = $state<string | null>(null);
	let formOpen = $state(false);
	let editing = $state<Party | null>(null);
	let payOpen = $state(false);
	let loaded = $state(false);
	let timer: ReturnType<typeof setTimeout> | undefined;
	const PAGE = 50;
	let page = $state(0);
	let hasMore = $state(false);


	async function load() {
		try {
			const r = await listParties(search, page * PAGE, PAGE + 1);
			hasMore = r.length > PAGE;
			rows = r.slice(0, PAGE);
			error = null;
		} catch (e) {
			error = errorMessage(e);
		} finally {
			loaded = true;
		}
	}

	async function open(id: string) {
		try {
			[selected, txns] = await Promise.all([getParty(id), partyTransactions(id)]);
		} catch (e) {
			error = errorMessage(e);
		}
	}

	onMount(load);

	function onsearch() {
		clearTimeout(timer);
		timer = setTimeout(() => {
			page = 0;
			void load();
		}, 150);
	}

	async function saved(p: Party) {
		formOpen = false;
		await load();
		await open(p.id);
	}

	function balanceText(b: number) {
		if (b === 0) return 'Settled';
		return b > 0 ? `To receive ${formatPaise(b)}` : `To pay ${formatPaise(-b)}`;
	}
</script>

<PageHeader title="Parties" subtitle="Customers and suppliers">
	{#snippet actions()}
		{#if app.can('parties.edit')}
			<Button variant="secondary" onclick={doImport}>Import CSV</Button>
			<Button onclick={() => { editing = null; formOpen = true; }}><Icon name="plus" size={16} /> Add party</Button>
		{/if}
	{/snippet}
</PageHeader>

{#if error}<Alert tone="danger">{error}</Alert>{/if}
{#if notice}
	<Alert tone={importErrors.length ? 'warning' : 'success'} title={notice}>
		{#if importErrors.length}<ul class="errs">{#each importErrors.slice(0, 8) as e (e)}<li>{e}</li>{/each}</ul>{/if}
		<button class="tpl" onclick={() => saveImportTemplate('parties')}>Download the CSV template</button>
	</Alert>
{/if}

<div class="split">
	<section class="list">
		<div class="tools"><SearchInput bind:value={search} placeholder="Search name, phone or GSTIN" oninput={onsearch} /></div>
		{#if loaded && rows.length === 0}
			<EmptyState icon="parties" title={search ? 'No matching parties' : 'No parties yet'} text={search ? undefined : 'Add your customers and suppliers to bill them and track what they owe.'} />
		{:else}
			<ul>
				{#each rows as r (r.id)}
					<li>
						<button class:active={selected?.id === r.id} onclick={() => open(r.id)}>
							<span class="name">{r.name}</span>
							<span class="bal num" class:pos={r.balance > 0} class:neg={r.balance < 0}>
								{r.balance === 0 ? '—' : formatPaise(Math.abs(r.balance))}
							</span>
							<span class="meta">{r.phone ?? r.gstin ?? (r.partyType === 'supplier' ? 'Supplier' : 'Customer')}</span>
							<span class="meta right">{r.balance > 0 ? 'to receive' : r.balance < 0 ? 'to pay' : ''}</span>
						</button>
					</li>
				{/each}
			</ul>
			<Pager {page} pageSize={PAGE} shown={rows.length} {hasMore} onchange={(p) => { page = p; void load(); }} />
		{/if}
	</section>

	<section class="detail">
		{#if !selected}
			<EmptyState icon="parties" title="Select a party" text="See their balance and every transaction with them." />
		{:else}
			<header class="dh">
				<div>
					<h2>{selected.name}</h2>
					<p class="sub">
						{selected.phone ?? 'No phone'} · {selected.gstin ?? 'No GSTIN'}
						{#if selected.creditDays != null}· {selected.creditDays}-day credit{/if}
					</p>
				</div>
				<div class="acts">
					{#if app.can('payments.record') && selected.balance !== 0}
						<Button onclick={() => (payOpen = true)}>{selected.balance > 0 ? 'Receive payment' : 'Make payment'}</Button>
					{/if}
					{#if app.can('parties.edit')}
						<Button variant="secondary" onclick={() => { editing = selected; formOpen = true; }}>Edit</Button>
					{/if}
				</div>
			</header>
			<div class="balance" class:pos={selected.balance > 0} class:neg={selected.balance < 0}>
				<span>Balance</span>
				<strong class="num">{balanceText(selected.balance)}</strong>
			</div>
			<h3>Transactions</h3>
			{#if txns.length === 0}
				<p class="muted">No transactions yet.</p>
			{:else}
				<table>
					<thead><tr><th>Date</th><th>Type</th><th>Number</th><th class="r">Amount</th><th>Status</th></tr></thead>
					<tbody>
						{#each txns as t (t.id)}
							<tr>
								<td>{formatIsoDate(t.date)}</td>
								<td>{t.kind in KINDS ? KINDS[t.kind as keyof typeof KINDS].label : txnLabel(t.kind)}</td>
								<td>
									{#if !t.kind.startsWith('payment')}<a href="/documents/{t.id}">{t.number}</a>{:else}{t.number}{/if}
								</td>
								<td class="r num">{formatPaise(t.amount)}</td>
								<td>
									{#if t.status === 'cancelled'}<Badge tone="danger">Cancelled</Badge>{:else}<Badge tone="success">{t.kind.startsWith('payment') ? 'Received' : 'Issued'}</Badge>{/if}
								</td>
							</tr>
						{/each}
					</tbody>
				</table>
			{/if}
		{/if}
	</section>
</div>

<PartyForm open={formOpen} party={editing} onclose={() => (formOpen = false)} onsaved={saved} />
{#if selected}
	<PaymentDialog
		open={payOpen}
		direction={selected.balance >= 0 ? 'in' : 'out'}
		partyId={selected.id}
		partyName={selected.name}
		suggested={Math.abs(selected.balance)}
		onclose={() => (payOpen = false)}
		onsaved={async () => { payOpen = false; await load(); if (selected) await open(selected.id); }}
	/>
{/if}

<style>
	.errs {
		margin: 4px 0;
		padding-left: 18px;
		font-size: var(--text-xs);
	}
	.tpl {
		border: 0;
		background: none;
		color: var(--green-800);
		cursor: pointer;
		padding: 0;
	}
	.split {
		display: grid;
		grid-template-columns: minmax(280px, 360px) 1fr;
		gap: var(--space-4);
		align-items: start;
		min-height: 0;
	}
	section {
		background: var(--color-surface);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-lg);
	}
	.list {
		display: flex;
		flex-direction: column;
		max-height: calc(100vh - 190px);
	}
	.tools {
		padding: var(--space-3);
		border-bottom: 1px solid var(--color-border);
	}
	ul {
		list-style: none;
		margin: 0;
		padding: var(--space-1);
		overflow-y: auto;
	}
	li button {
		width: 100%;
		display: grid;
		grid-template-columns: 1fr auto;
		gap: 2px var(--space-2);
		text-align: left;
		border: 0;
		background: none;
		padding: var(--space-2) var(--space-3);
		border-radius: var(--radius-md);
		cursor: pointer;
	}
	li button:hover {
		background: var(--gray-50);
	}
	li button.active {
		background: var(--lime-100);
	}
	.name {
		font-weight: var(--weight-medium);
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.meta {
		font-size: var(--text-xs);
		color: var(--color-text-subtle);
	}
	.right {
		text-align: right;
	}
	.bal {
		font-weight: var(--weight-semibold);
	}
	.pos {
		color: var(--success-600);
	}
	.neg {
		color: var(--danger-600);
	}
	.detail {
		padding: var(--space-5);
		min-height: 300px;
	}
	.dh {
		display: flex;
		justify-content: space-between;
		gap: var(--space-4);
		align-items: flex-start;
	}
	.sub {
		color: var(--color-text-muted);
		font-size: var(--text-sm);
		margin-top: 2px;
	}
	.acts {
		display: flex;
		gap: var(--space-2);
	}
	.balance {
		margin: var(--space-4) 0 var(--space-5);
		padding: var(--space-3) var(--space-4);
		border-radius: var(--radius-md);
		background: var(--gray-50);
		display: flex;
		justify-content: space-between;
		align-items: center;
	}
	.balance.pos {
		background: var(--success-50);
	}
	.balance.neg {
		background: var(--danger-50);
	}
	h3 {
		margin-bottom: var(--space-2);
	}
	.muted {
		color: var(--color-text-muted);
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
		padding: var(--space-2);
		border-bottom: 1px solid var(--color-border);
	}
	td {
		padding: var(--space-2);
		border-bottom: 1px solid var(--gray-100);
	}
	.r {
		text-align: right;
	}
</style>
