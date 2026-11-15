<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import StatCard from '#lib/components/StatCard.svelte';
	import Card from '#lib/components/Card.svelte';
	import Button from '#lib/components/Button.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import Badge from '#lib/components/Badge.svelte';
	import Segmented from '#lib/components/Segmented.svelte';
	import BarChart from '#lib/components/BarChart.svelte';
	import { errorMessage } from '#lib/services/ipc.ts';
	import { formatIsoDate, formatPaise } from '#lib/format/money.ts';
	import { txnLabel } from '#lib/format/labels.ts';
	import { app } from '#lib/stores/session.svelte.ts';
	import type { DashboardSummary, IntegrityReport, RecentTxn, TrendPoint } from '#lib/types/api.ts';
	import { dashboardSummary, recentTransactions, salesTrend, verifyData } from './api.ts';
	import { overdueInvoices, shareDocument } from '#lib/services/extras.ts';
	import type { Overdue } from '#lib/types/api.ts';
	let overdue = $state<Overdue[]>([]);

	type Period = 'week' | 'month' | 'year';
	let summary = $state<DashboardSummary | null>(null);
	let trend = $state<TrendPoint[]>([]);
	let period = $state<Period>('month');
	let recent = $state<RecentTxn[]>([]);
	let error = $state<string | null>(null);
	let report = $state<IntegrityReport | null>(null);
	let checking = $state(false);
	let checkError = $state<string | null>(null);

	const fmt = (v: number | null | undefined) => (v === null || v === undefined ? null : formatPaise(v));
	const firstName = $derived(app.session?.user.displayName.split(' ')[0] ?? '');
	const canMoney = $derived(app.can('dashboard.view_financials'));

	const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
	const WEEKDAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
	const points = $derived(
		trend.map((p) => {
			const [y, m, d] = p.key.split('-').map(Number) as [number, number, number];
			const date = new Date(y, m - 1, d);
			const label = period === 'year' ? (MONTHS[m - 1] ?? '') : period === 'week' ? `${WEEKDAYS[date.getDay()]} ${d}` : String(d);
			const title = period === 'year' ? `${MONTHS[m - 1]} ${y}` : formatIsoDate(p.key);
			return { label, value: p.sales, secondary: p.received, title };
		})
	);
	const periodSales = $derived(trend.reduce((s, p) => s + p.sales, 0));
	const periodReceived = $derived(trend.reduce((s, p) => s + p.received, 0));
	const periodInvoices = $derived(trend.reduce((s, p) => s + p.invoices, 0));
	const change = $derived.by(() => {
		if (!summary || summary.salesThisMonth == null || !summary.salesLastMonth) return null;
		return Math.round(((summary.salesThisMonth - summary.salesLastMonth) / summary.salesLastMonth) * 100);
	});

	async function loadTrend() {
		if (!canMoney) return;
		try {
			trend = await salesTrend(period);
		} catch (e) {
			error = errorMessage(e);
		}
	}

	onMount(async () => {
		try {
			const [s, r] = await Promise.all([dashboardSummary(), app.can('sales.view') ? recentTransactions() : Promise.resolve([])]);
			summary = s;
			recent = r;
		} catch (e) {
			error = errorMessage(e);
		}
		await loadTrend();
		if (app.can('sales.view')) overdue = await overdueInvoices().catch(() => []);
	});

	async function runCheck() {
		checking = true;
		checkError = null;
		try {
			report = await verifyData();
		} catch (e) {
			checkError = errorMessage(e);
		} finally {
			checking = false;
		}
	}
</script>

<div class="page">
	<header class="head">
		<div>
			<h1>Good to see you, {firstName}</h1>
			<p class="sub">Here's where {app.session?.business?.name} stands today.</p>
		</div>
		{#if app.can('sales.create')}
			<div class="quick">
				<Button onclick={() => goto('/documents/new?type=sale_invoice')}><Icon name="plus" size={16} /> New sale</Button>
			</div>
		{/if}
	</header>

	{#if error}<Alert tone="danger">{error}</Alert>{/if}

	<section class="stats" aria-label="Balances" aria-busy={summary === null}>
		<StatCard label="To receive" icon="sales" value={summary ? fmt(summary.receivable) : '—'} hint="From customers" emphasis />
		<StatCard label="To pay" icon="purchases" value={summary ? fmt(summary.payable) : '—'} hint="To suppliers" />
		<StatCard label="Cash in hand" icon="expenses" value={summary ? fmt(summary.cashInHand) : '—'} />
		<StatCard
			label="Bank balance"
			icon="bank"
			value={summary ? fmt(summary.bankBalance) : '—'}
			hint={summary && summary.bankAccountCount === 0 ? 'No bank accounts added yet' : `${summary?.bankAccountCount ?? 0} account(s)`}
		/>
	</section>

	{#if canMoney}
		<Card>
			<div class="ch">
				<div>
					<h3>Sales</h3>
					<p class="big num">{formatPaise(periodSales)}</p>
					<p class="muted">
						{periodInvoices} invoice{periodInvoices === 1 ? '' : 's'} · {formatPaise(periodReceived)} received
						{#if period === 'month' && change !== null}
							· <span class:up={change >= 0} class:down={change < 0}>{change >= 0 ? '▲' : '▼'} {Math.abs(change)}% vs last month</span>
						{/if}
					</p>
				</div>
				<Segmented
					label="Chart period"
					bind:value={period}
					onchange={loadTrend}
					options={[
						{ value: 'week', label: 'Last 7 days' },
						{ value: 'month', label: 'This month' },
						{ value: 'year', label: 'This FY' }
					]}
				/>
			</div>
			{#if periodSales === 0 && periodReceived === 0}
				<div class="nodata">
					<p>No sales in this period yet.</p>
					{#if app.can('sales.create')}<Button variant="secondary" size="sm" onclick={() => goto('/documents/new?type=sale_invoice')}>Create an invoice</Button>{/if}
				</div>
			{:else}
				<BarChart {points} primaryLabel="Sales" secondaryLabel="Received" />
			{/if}
		</Card>
	{/if}

	{#if overdue.length > 0}
		<Card title="Payment reminders — {overdue.length} overdue">
			<table>
				<tbody>
					{#each overdue.slice(0, 6) as o (o.documentId)}
						<tr>
							<td><a href="/documents/{o.documentId}">#{o.docNumber}</a> <span class="pn">{o.partyName}</span></td>
							<td class="d">{o.daysOverdue} day{o.daysOverdue === 1 ? '' : 's'} late</td>
							<td class="r num">{formatPaise(o.balance)}</td>
							<td class="r">
								<Button size="sm" variant="secondary" disabled={!o.partyPhone} title={o.partyPhone ? 'Opens WhatsApp with a reminder message' : 'No phone number saved for this party'} onclick={() => shareDocument(o.documentId, 'whatsapp', true).catch(() => {})}>Remind</Button>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</Card>
	{/if}

	<div class="grid">
		<Card title="Recent transactions">
			{#if recent.length === 0}
				<p class="muted">No transactions yet. Sales and payments you record will appear here.</p>
			{:else}
				<table>
					<tbody>
						{#each recent as t (t.id)}
							<tr>
								<td class="d">{formatIsoDate(t.date)}</td>
								<td>
									{#if !t.kind.startsWith('payment')}<a href="/documents/{t.id}">{txnLabel(t.kind)} #{t.number}</a>{:else}{txnLabel(t.kind)} {t.number}{/if}
									<span class="pn">{t.partyName}</span>
								</td>
								<td class="r num">
									{formatPaise(t.amount)}
									{#if t.status === 'cancelled'}<Badge tone="danger">Cancelled</Badge>{/if}
								</td>
							</tr>
						{/each}
					</tbody>
				</table>
			{/if}
		</Card>

		<div class="side">
			{#if summary && summary.stockValue !== null}
				<Card title="Stock">
					<div class="kv"><span>Stock value</span><strong class="num">{formatPaise(summary.stockValue)}</strong></div>
					<div class="kv">
						<span>Low stock items</span>
						{#if summary.lowStockCount > 0}
							<a href="/items?filter=low"><Badge tone="warning">{summary.lowStockCount}</Badge></a>
						{:else}<Badge tone="success">None</Badge>{/if}
					</div>
					<p class="fine">Valued at purchase price.</p>
				</Card>
			{/if}

			{#if app.can('backup.create')}
				<Card title="Data safety">
					<p class="muted">Encrypted and stored only on this computer.</p>
					<div class="check">
						<Button variant="secondary" size="sm" onclick={runCheck} loading={checking}><Icon name="shield" size={14} /> Verify data</Button>
					</div>
					{#if checkError}
						<Alert tone="danger">{checkError}</Alert>
					{:else if report}
						{#if report.healthy}
							<Alert tone="success" title="All checks passed">Database, links, accounting balance and audit trail are intact.</Alert>
						{:else}
							<Alert tone="danger" title="Problems found">
								{#if !report.sqliteOk}Database structure. {/if}
								{#if !report.foreignKeysOk}Links between records. {/if}
								{#if report.unbalancedEntries > 0}{report.unbalancedEntries} unbalanced entries. {/if}
								{#if !report.auditChainOk}Audit trail altered.{/if}
							</Alert>
						{/if}
					{/if}
				</Card>
			{/if}
		</div>
	</div>
</div>

<style>
	.page {
		display: flex;
		flex-direction: column;
		gap: var(--space-5);
		max-width: 1280px;
	}
	.head {
		display: flex;
		justify-content: space-between;
		align-items: flex-end;
	}
	.sub {
		color: var(--color-text-muted);
		margin-top: var(--space-1);
	}
	.stats {
		display: grid;
		grid-template-columns: repeat(4, minmax(0, 1fr));
		gap: var(--space-4);
	}
	.ch {
		display: flex;
		justify-content: space-between;
		align-items: flex-start;
		gap: var(--space-4);
		margin-bottom: var(--space-4);
	}
	.big {
		font-size: var(--text-2xl);
		font-weight: var(--weight-semibold);
		color: var(--green-900);
	}
	.muted {
		color: var(--color-text-muted);
		font-size: var(--text-sm);
	}
	.up {
		color: var(--success-600);
	}
	.down {
		color: var(--danger-600);
	}
	.nodata {
		height: 180px;
		display: grid;
		place-content: center;
		justify-items: center;
		gap: var(--space-3);
		color: var(--color-text-muted);
		background: var(--gray-25);
		border-radius: var(--radius-md);
	}
	.grid {
		display: grid;
		grid-template-columns: 2fr 1fr;
		gap: var(--space-4);
		align-items: start;
	}
	.side {
		display: grid;
		gap: var(--space-4);
	}
	table {
		width: 100%;
		border-collapse: collapse;
		font-size: var(--text-sm);
	}
	td {
		padding: var(--space-2) 0;
		border-bottom: 1px solid var(--gray-100);
	}
	.d {
		width: 110px;
		color: var(--color-text-muted);
	}
	.pn {
		display: block;
		font-size: var(--text-xs);
		color: var(--color-text-subtle);
	}
	.r {
		text-align: right;
	}
	a {
		text-decoration: none;
		font-weight: var(--weight-medium);
	}
	.kv {
		display: flex;
		justify-content: space-between;
		align-items: center;
		padding: var(--space-2) 0;
	}
	.fine {
		font-size: var(--text-xs);
		color: var(--color-text-subtle);
	}
	.check {
		margin: var(--space-3) 0;
	}
	@media (max-width: 1100px) {
		.stats {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
		.grid {
			grid-template-columns: 1fr;
		}
	}
</style>
