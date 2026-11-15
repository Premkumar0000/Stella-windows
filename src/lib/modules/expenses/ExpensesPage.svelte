<script lang="ts">
	import PageHeader from '#lib/components/PageHeader.svelte';
	import Button from '#lib/components/Button.svelte';
	import Badge from '#lib/components/Badge.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import Modal from '#lib/components/Modal.svelte';
	import TextField from '#lib/components/TextField.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	import Segmented from '#lib/components/Segmented.svelte';
	import DateRange from '#lib/components/DateRange.svelte';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import Pager from '#lib/components/Pager.svelte';
	import { errorMessage } from '#lib/services/ipc.ts';
	import { parseRupees } from '#lib/format/input.ts';
	import { formatIsoDate, formatPaise, formatRate, todayIso } from '#lib/format/money.ts';
	import { GST_RATES, PAYMENT_MODES, modeLabel } from '#lib/format/labels.ts';
	import { app } from '#lib/stores/session.svelte.ts';
	import { listMoneyAccounts } from '#lib/modules/banking/api.ts';
	import type { CashEntry, Category, EntryType, MoneyAccount, PaymentMode } from '#lib/types/api.ts';
	import { cancelCashEntry, createCashEntry, createCategory, listCashEntries, listCategories } from './api.ts';

	let type = $state<EntryType>('expense');
	let from = $state('');
	let to = $state('');
	let cats = $state<Category[]>([]);
	let selectedCat = $state<string | null>(null);
	let entries = $state<CashEntry[]>([]);
	const PAGE = 50;
	let page = $state(0);
	const pageRows = $derived(entries.slice(page * PAGE, page * PAGE + PAGE));
	let banks = $state<MoneyAccount[]>([]);
	let error = $state<string | null>(null);

	let open = $state(false);
	let f = $state({ date: todayIso(), categoryId: '', paidTo: '', description: '', amount: '', incl: true, gst: '0', mode: 'cash' as PaymentMode, bank: '', reference: '' });
	let formError = $state<string | null>(null);
	let busy = $state(false);
	let newCat = $state('');
	let cancelId = $state<string | null>(null);
	let reason = $state('');

	const isExpense = $derived(type === 'expense');
	const claimsGst = $derived(app.session?.business?.gstRegistration === 'regular');
	const total = $derived(entries.filter((e) => e.status === 'recorded').reduce((s, e) => s + e.total, 0));

	async function load() {
		if (!from || !to) return;
		try {
			[cats, entries] = await Promise.all([listCategories(type, from, to), listCashEntries(type, selectedCat, from, to)]);
			page = 0;
			error = null;
		} catch (e) {
			error = errorMessage(e);
		}
	}
	$effect(() => {
		void type;
		void selectedCat;
		if (from && to) void load();
	});

	async function openForm() {
		banks = (await listMoneyAccounts().catch(() => [])).filter((a) => a.kind === 'bank');
		f = { date: todayIso(), categoryId: selectedCat ?? cats[0]?.id ?? '', paidTo: '', description: '', amount: '', incl: true, gst: '0', mode: 'cash', bank: banks[0]?.accountId ?? '', reference: '' };
		formError = null;
		open = true;
	}

	async function addCategory() {
		if (!newCat.trim()) return;
		try {
			const c = await createCategory(type, newCat);
			newCat = '';
			await load();
			f.categoryId = c.id;
		} catch (e) {
			formError = errorMessage(e);
		}
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		const amount = parseRupees(f.amount);
		if (!amount) {
			formError = 'Enter the amount';
			return;
		}
		busy = true;
		formError = null;
		try {
			await createCashEntry({
				entryType: type,
				entryDate: f.date,
				categoryId: f.categoryId,
				partyId: null,
				partyName: f.paidTo.trim() || null,
				partyGstin: null,
				description: f.description.trim() || null,
				amount,
				amountIncludesTax: f.incl,
				gstRate: isExpense ? Number(f.gst) : 0,
				mode: f.mode,
				bankAccountId: f.mode === 'cash' ? null : f.bank || null,
				reference: f.reference.trim() || null
			});
			open = false;
			await load();
		} catch (err) {
			formError = errorMessage(err);
		} finally {
			busy = false;
		}
	}

	async function doCancel() {
		if (!cancelId) return;
		try {
			await cancelCashEntry(cancelId, reason);
			cancelId = null;
			await load();
		} catch (e) {
			error = errorMessage(e);
		}
	}
</script>

<PageHeader title="Expenses" subtitle="Business expenses and other income, by category">
	{#snippet actions()}
		{#if app.can('expenses.record')}
			<Button onclick={openForm}><Icon name="plus" size={16} /> Add {isExpense ? 'expense' : 'income'}</Button>
		{/if}
	{/snippet}
</PageHeader>

<div class="bar">
	<Segmented label="Type" bind:value={type} onchange={() => (selectedCat = null)} options={[{ value: 'expense', label: 'Expenses' }, { value: 'other_income', label: 'Other income' }]} />
	<DateRange bind:from bind:to onchange={load} />
</div>
{#if error}<Alert tone="danger">{error}</Alert>{/if}

<div class="split">
	<section class="cats">
		<button class:on={selectedCat === null} onclick={() => (selectedCat = null)}>
			<span>All categories</span><strong class="num">{formatPaise(cats.reduce((s, c) => s + c.total, 0))}</strong>
		</button>
		{#each cats as c (c.id)}
			<button class:on={selectedCat === c.id} onclick={() => (selectedCat = c.id)}>
				<span>{c.name}</span><span class="num muted">{c.total ? formatPaise(c.total) : '—'}</span>
			</button>
		{/each}
	</section>
	<section class="list">
		{#if entries.length === 0}
			<EmptyState icon="expenses" title="Nothing recorded in this period" text={isExpense ? 'Record rent, salaries, electricity and other costs. GST on expenses counts towards input tax credit.' : 'Record interest, commission and other income that is not from sales.'} />
		{:else}
			<div class="head">Total: <strong class="num">{formatPaise(total)}</strong></div>
			<table>
				<thead><tr><th>Date</th><th>No.</th><th>Category</th><th>Details</th><th>Mode</th>{#if isExpense}<th class="r">GST</th>{/if}<th class="r">Total</th><th></th></tr></thead>
				<tbody>
					{#each pageRows as e (e.id)}
						<tr class:cancelled={e.status === 'cancelled'}>
							<td>{formatIsoDate(e.entryDate)}</td>
							<td>{e.entryNumber}</td>
							<td>{e.categoryName}</td>
							<td>{[e.partyName, e.description].filter(Boolean).join(' — ')}</td>
							<td>{modeLabel(e.mode)}</td>
							{#if isExpense}<td class="r num">{e.tax ? formatPaise(e.tax) : ''}</td>{/if}
							<td class="r num">{formatPaise(e.total)}</td>
							<td>
								{#if e.status === 'cancelled'}<Badge tone="danger">Cancelled</Badge>
								{:else if app.can('purchases.modify_posted')}<button class="lnk" onclick={() => { cancelId = e.id; reason = ''; }}>Cancel</button>{/if}
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
			<Pager {page} pageSize={PAGE} shown={pageRows.length} hasMore={(page + 1) * PAGE < entries.length} total={entries.length} onchange={(p) => (page = p)} />
		{/if}
	</section>
</div>

<Modal {open} title={isExpense ? 'Add expense' : 'Add other income'} onclose={() => (open = false)}>
	<form id="exp-form" class="ef" onsubmit={save} novalidate>
		{#if formError}<Alert tone="danger">{formError}</Alert>{/if}
		<div class="row">
			<SelectField label="Category" bind:value={f.categoryId} options={cats.map((c) => ({ value: c.id, label: c.name }))} />
			<TextField label="Date" type="date" bind:value={f.date} />
		</div>
		<div class="row">
			<TextField label="New category" bind:value={newCat} maxlength={60} placeholder="Optional" />
			<div class="addcat"><Button variant="secondary" size="sm" onclick={addCategory} disabled={!newCat.trim()}>Add category</Button></div>
		</div>
		<div class="row">
			<TextField label="Amount (₹)" bind:value={f.amount} inputmode="decimal" required />
			{#if isExpense && claimsGst}
				<SelectField label="GST on bill" bind:value={f.gst} options={GST_RATES.map((r) => ({ value: String(r), label: r ? formatRate(r) : 'No GST' }))} />
			{/if}
		</div>
		{#if isExpense && claimsGst && f.gst !== '0'}
			<label class="check"><input type="checkbox" bind:checked={f.incl} /> Amount includes GST</label>
		{/if}
		<div class="row">
			<TextField label={isExpense ? 'Paid to' : 'Received from'} bind:value={f.paidTo} maxlength={120} />
			<TextField label="Description" bind:value={f.description} maxlength={300} />
		</div>
		<div class="row">
			<SelectField label="Mode" bind:value={f.mode} options={PAYMENT_MODES} />
			{#if f.mode !== 'cash'}
				{#if banks.length}
					<SelectField label="Account" bind:value={f.bank} options={banks.map((b) => ({ value: b.accountId, label: b.name }))} />
				{:else}
					<Alert tone="warning">Add a bank account in Cash & Bank first.</Alert>
				{/if}
			{/if}
		</div>
	</form>
	{#snippet footer()}
		<Button variant="secondary" onclick={() => (open = false)}>Cancel</Button>
		<Button type="submit" form="exp-form" loading={busy} disabled={!f.categoryId}>Save</Button>
	{/snippet}
</Modal>

<Modal open={cancelId !== null} title="Cancel entry?" width={420} onclose={() => (cancelId = null)}>
	<div class="ef">
		<p>The entry stays in your records marked cancelled and its accounting is reversed.</p>
		<TextField label="Reason" bind:value={reason} required maxlength={200} />
	</div>
	{#snippet footer()}
		<Button variant="secondary" onclick={() => (cancelId = null)}>Keep</Button>
		<Button variant="danger" onclick={doCancel} disabled={!reason.trim()}>Cancel entry</Button>
	{/snippet}
</Modal>

<style>
	.bar {
		display: flex;
		align-items: flex-end;
		gap: var(--space-4);
		margin-bottom: var(--space-4);
	}
	.split {
		display: grid;
		grid-template-columns: 260px 1fr;
		gap: var(--space-4);
		align-items: start;
	}
	section {
		background: var(--color-surface);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-lg);
	}
	.cats {
		padding: var(--space-2);
		display: grid;
		gap: 2px;
	}
	.cats button {
		display: flex;
		justify-content: space-between;
		gap: var(--space-2);
		border: 0;
		background: none;
		padding: 6px var(--space-2);
		border-radius: var(--radius-sm);
		cursor: pointer;
		text-align: left;
	}
	.cats button:hover {
		background: var(--gray-50);
	}
	.cats button.on {
		background: var(--lime-200);
		color: var(--green-900);
		font-weight: var(--weight-semibold);
	}
	.muted {
		color: var(--color-text-muted);
	}
	.list {
		overflow: hidden;
	}
	.head {
		padding: var(--space-3) var(--space-4);
		border-bottom: 1px solid var(--color-border);
		text-align: right;
		font-size: var(--text-sm);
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
		padding: var(--space-2) var(--space-3);
		border-bottom: 1px solid var(--color-border);
	}
	td {
		padding: var(--space-2) var(--space-3);
		border-bottom: 1px solid var(--gray-100);
	}
	tr.cancelled td {
		color: var(--color-text-subtle);
		text-decoration: line-through;
	}
	tr.cancelled td:last-child {
		text-decoration: none;
	}
	.r {
		text-align: right;
	}
	.lnk {
		border: 0;
		background: none;
		color: var(--danger-600);
		cursor: pointer;
		font-size: var(--text-xs);
	}
	.ef {
		display: grid;
		gap: var(--space-4);
	}
	.row {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: var(--space-3);
		align-items: end;
	}
	.addcat {
		padding-bottom: 4px;
	}
	.check {
		display: flex;
		gap: var(--space-2);
		align-items: center;
	}
</style>
