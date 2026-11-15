<script lang="ts">
	import { printPage, savePdf } from '#lib/services/extras.ts';
	import { canSavePdf } from '#lib/services/platform.ts';
	import { onMount } from 'svelte';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import Button from '#lib/components/Button.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import DateRange from '#lib/components/DateRange.svelte';
	import ReportTable from '#lib/components/ReportTable.svelte';
	import Autocomplete from '#lib/components/Autocomplete.svelte';
	import { errorMessage } from '#lib/services/ipc.ts';
	import { app } from '#lib/stores/session.svelte.ts';
	import { listParties } from '#lib/modules/parties/api.ts';
	import type { MoneyAccount, PartyRow, Report } from '#lib/types/api.ts';
	import { listMoneyAccounts } from '#lib/modules/banking/api.ts';
	import { exportReport, runReport } from './api.ts';

	interface Def {
		name: string;
		label: string;
		range: 'period' | 'asof' | 'none';
		perm: string;
		party?: boolean;
		account?: boolean;
	}
	const groups: { title: string; items: Def[] }[] = [
		{
			title: 'Transactions',
			items: [
				{ name: 'sales', label: 'Sale report', range: 'period', perm: 'reports.view' },
				{ name: 'purchases', label: 'Purchase report', range: 'period', perm: 'reports.view' },
				{ name: 'day_book', label: 'Day book', range: 'period', perm: 'reports.view' },
				{ name: 'sale_returns', label: 'Credit notes', range: 'period', perm: 'reports.view' },
				{ name: 'purchase_returns', label: 'Debit notes', range: 'period', perm: 'reports.view' }
			]
		},
		{
			title: 'Parties',
			items: [
				{ name: 'party_statement', label: 'Party statement', range: 'period', perm: 'reports.view', party: true },
				{ name: 'all_parties', label: 'All parties (receivable / payable)', range: 'none', perm: 'reports.view' }
			]
		},
		{
			title: 'Items & stock',
			items: [
				{ name: 'stock_summary', label: 'Stock summary', range: 'none', perm: 'reports.view' },
				{ name: 'low_stock', label: 'Low stock', range: 'none', perm: 'reports.view' },
				{ name: 'item_sales', label: 'Item-wise sales', range: 'period', perm: 'reports.view' },
				{ name: 'item_purchases', label: 'Item-wise purchases', range: 'period', perm: 'reports.view' },
				{ name: 'godown_stock', label: 'Godown-wise stock', range: 'none', perm: 'reports.view' },
				{ name: 'expiring', label: 'Expiring stock (30 days)', range: 'none', perm: 'reports.view' }
			]
		},
		{
			title: 'Accounts',
			items: [
				{ name: 'profit_loss', label: 'Profit & loss', range: 'period', perm: 'reports.view_profit' },
				{ name: 'balance_sheet', label: 'Balance sheet', range: 'asof', perm: 'reports.view_profit' },
				{ name: 'trial_balance', label: 'Trial balance', range: 'asof', perm: 'reports.view_profit' },
				{ name: 'cash_flow', label: 'Cash flow', range: 'period', perm: 'reports.view_profit' },
				{ name: 'account_book', label: 'Cash book / bank book', range: 'period', perm: 'reports.view_profit', account: true }
			]
		},
		{
			title: 'Expenses & income',
			items: [
				{ name: 'expenses', label: 'Expense report', range: 'period', perm: 'reports.view' },
				{ name: 'other_income', label: 'Other income report', range: 'period', perm: 'reports.view' }
			]
		}
	];

	let current = $state<Def>(groups[0]!.items[0]!);
	let activeGroup = $state(groups[0]!.title);
	function pick(d: Def) {
		current = d;
		report = null;
		void load();
	}
	let from = $state('');
	let to = $state('');
	let party = $state<PartyRow | null>(null);
	let partyText = $state('');
	let report = $state<Report | null>(null);
	let moneyAccounts = $state<MoneyAccount[]>([]);
	let accountId = $state('');
	let error = $state<string | null>(null);
	let busy = $state(false);
	let saved = $state<string | null>(null);

	// Reports with many columns print in landscape so nothing is cut off.
	const paperFor = () => ((report?.columns.length ?? 0) > 6 ? 'A4L' : 'A4');

	const request = () => ({
		name: current.name,
		from: current.range === 'period' ? from : null,
		to: current.range === 'none' ? null : to,
		partyId: party?.id ?? null,
		accountId: current.account ? accountId || null : null
	});

	async function load() {
		if ((current.party && !party) || (current.account && !accountId)) {
			report = null;
			return;
		}
		busy = true;
		error = null;
		saved = null;
		try {
			report = await runReport(request());
		} catch (e) {
			error = errorMessage(e);
			report = null;
		} finally {
			busy = false;
		}
	}

	async function doExport() {
		try {
			saved = await exportReport(request());
		} catch (e) {
			error = errorMessage(e);
		}
	}

	onMount(async () => {
		moneyAccounts = await listMoneyAccounts().catch(() => []);
		const q = new URLSearchParams(location.search);
		accountId = q.get('account') ?? moneyAccounts[0]?.accountId ?? '';
		const r = q.get('r');
		const def = groups.flatMap((g) => g.items).find((d) => d.name === r);
		if (def) {
			current = def;
			activeGroup = groups.find((g) => g.items.includes(def))?.title ?? activeGroup;
		}
	});
	$effect(() => {
		if (from && to) void load();
	});
</script>

<PageHeader title="Reports" subtitle="Calculated from your ledger, documents and stock — print or export any report" />

<div class="picker" role="tablist" aria-label="Report groups">
	{#each groups as g (g.title)}
		{@const items = g.items.filter((d) => app.can(d.perm))}
		{#if items.length}
			<button role="tab" class="grp" class:on={activeGroup === g.title} aria-selected={activeGroup === g.title} onclick={() => { activeGroup = g.title; pick(items[0]!); }}>{g.title}</button>
		{/if}
	{/each}
</div>
<div class="chips" aria-label="Reports">
	{#each (groups.find((g) => g.title === activeGroup)?.items ?? []).filter((d) => app.can(d.perm)) as d (d.name)}
		<button class="chip" class:on={current.name === d.name} onclick={() => pick(d)}>{d.label}</button>
	{/each}
</div>

<section class="view">
	<div class="controls">
		{#if current.range === 'period'}
			<DateRange bind:from bind:to onchange={load} />
		{:else if current.range === 'asof'}
			<div class="asof"><label>As on <input type="date" bind:value={to} onchange={load} /></label></div>
		{/if}
		{#if current.account}
			<label class="acctsel">Account
				<select bind:value={accountId} onchange={load}>
					{#each moneyAccounts as a (a.accountId)}<option value={a.accountId}>{a.name}</option>{/each}
				</select>
			</label>
		{/if}
		{#if current.party}
			<div class="party">
				<Autocomplete label="Party" placeholder="Choose party" bind:text={partyText} search={(q) => listParties(q)} onpick={(p: PartyRow) => { party = p; partyText = p.name; void load(); }}>
					{#snippet row(p: PartyRow)}<span>{p.name}</span>{/snippet}
				</Autocomplete>
			</div>
		{/if}
		<div class="acts">
			<Button variant="secondary" onclick={() => printPage(paperFor()).catch((e) => (error = errorMessage(e)))} disabled={!report}>Print</Button>
			{#if canSavePdf}<Button variant="secondary" onclick={async () => { try { saved = await savePdf(report?.title ?? 'Report', paperFor()); } catch (e) { error = errorMessage(e); } }} disabled={!report}>Save PDF</Button>{/if}
			<Button variant="secondary" onclick={doExport} disabled={!report}>Export CSV</Button>
		</div>
	</div>
	{#if error}<Alert tone="danger">{error}</Alert>{/if}
	{#if saved}<Alert tone="success">Saved {saved}</Alert>{/if}
	{#if current.party && !party}
		<p class="hint">Choose a party to see their statement.</p>
	{:else if report}
		<div class="paper" aria-busy={busy}>
			<div class="ph">
				<div>
					<h2>{report.title}</h2>
					<p class="sub">{app.session?.business?.name}{report.subtitle ? ` · ${report.subtitle}` : ''}</p>
				</div>
				<span class="count">{report.rows.length} row{report.rows.length === 1 ? '' : 's'}</span>
			</div>
			<ReportTable {report} />
		</div>
	{/if}
</section>

<style>
	.picker {
		display: flex;
		gap: var(--space-1);
		border-bottom: 1px solid var(--color-border);
		margin-bottom: var(--space-3);
	}
	.grp {
		border: 0;
		background: none;
		padding: var(--space-2) var(--space-3);
		cursor: pointer;
		color: var(--color-text-muted);
		font-weight: var(--weight-medium);
		border-bottom: 2px solid transparent;
		margin-bottom: -1px;
	}
	.grp.on {
		color: var(--green-900);
		border-bottom-color: var(--green-900);
	}
	.chips {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
		margin-bottom: var(--space-4);
	}
	.chip {
		border: 1px solid var(--color-border-strong);
		background: var(--color-surface);
		border-radius: var(--radius-full);
		padding: 5px 14px;
		cursor: pointer;
		font-size: var(--text-sm);
		color: var(--gray-700);
	}
	.chip:hover {
		background: var(--gray-50);
	}
	.chip.on {
		background: var(--green-900);
		border-color: var(--green-900);
		color: #fff;
	}
	.view {
		display: grid;
		gap: var(--space-3);
		min-width: 0;
	}
	.controls {
		display: flex;
		align-items: flex-end;
		gap: var(--space-3);
		flex-wrap: wrap;
	}
	.party {
		width: 260px;
	}
	.acts {
		margin-left: auto;
		display: flex;
		gap: var(--space-2);
	}
	.acctsel,
	.asof label {
		display: grid;
		gap: var(--space-1);
		font-size: var(--text-sm);
		font-weight: var(--weight-medium);
	}
	.acctsel select,
	.asof input {
		height: var(--control-height);
		border: 1px solid var(--color-border-strong);
		border-radius: var(--radius-md);
		padding: 0 var(--space-2);
		min-width: 200px;
	}
	.paper {
		background: var(--color-surface);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-lg);
		padding: var(--space-5);
		min-width: 0;
	}
	.ph {
		display: flex;
		justify-content: space-between;
		align-items: flex-start;
		margin-bottom: var(--space-3);
	}
	.sub {
		color: var(--color-text-muted);
		font-size: var(--text-sm);
	}
	.count {
		font-size: var(--text-xs);
		color: var(--color-text-subtle);
	}
	.hint {
		color: var(--color-text-muted);
	}
	@media print {
		.picker,
		.chips,
		.controls,
		.count,
		:global(.ph-page) {
			display: none !important;
		}
		.paper {
			border: 0;
			padding: 0;
		}
	}
</style>
