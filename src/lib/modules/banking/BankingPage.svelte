<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import Button from '#lib/components/Button.svelte';
	import Badge from '#lib/components/Badge.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import Modal from '#lib/components/Modal.svelte';
	import TextField from '#lib/components/TextField.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import { errorMessage } from '#lib/services/ipc.ts';
	import { parsePercent, parseRupees } from '#lib/format/input.ts';
	import { formatIsoDate, formatPaise, formatRate, todayIso } from '#lib/format/money.ts';
	import { app } from '#lib/stores/session.svelte.ts';
	import type { AccountRow, Cheque, JournalRow, Loan, MoneyAccount } from '#lib/types/api.ts';
	import { createBankAccount, listMoneyAccounts } from './api.ts';
	import * as acc from '#lib/modules/accounting/api.ts';

	type Tab = 'accounts' | 'transfers' | 'cheques' | 'loans';
	let tab = $state<Tab>('accounts');
	let accounts = $state<MoneyAccount[]>([]);
	let journals = $state<JournalRow[]>([]);
	let cheques = $state<Cheque[]>([]);
	let loans = $state<Loan[]>([]);
	let chart = $state<AccountRow[]>([]);
	let error = $state<string | null>(null);
	let ok = $state<string | null>(null);
	const manage = $derived(app.can('bank.manage'));

	async function load() {
		try {
			accounts = await listMoneyAccounts();
			[journals, cheques, loans] = await Promise.all([acc.listJournals(), acc.listCheques(), acc.listLoans()]);
			error = null;
		} catch (e) {
			error = errorMessage(e);
		}
	}
	onMount(load);
	const total = $derived(accounts.reduce((s, a) => s + (a.balance ?? 0), 0));
	const accountOptions = $derived(accounts.map((a) => ({ value: a.accountId, label: a.name })));
	const done = async (m: string) => {
		ok = m;
		modal = null;
		await load();
	};

	// One modal at a time.
	type Modal = 'bank' | 'transfer' | 'journal' | 'loan' | 'emi' | null;
	let modal = $state<Modal>(null);
	let formError = $state<string | null>(null);
	let busy = $state(false);
	async function run(fn: () => Promise<void>) {
		busy = true;
		formError = null;
		try {
			await fn();
		} catch (e) {
			formError = errorMessage(e);
		} finally {
			busy = false;
		}
	}

	let bank = $state({ displayName: '', bankName: '', accountNumber: '', ifsc: '', holderName: '', upiId: '', opening: '', print: true });
	let tr = $state({ from: '', to: '', amount: '', date: todayIso(), note: '' });
	let jr = $state({ date: todayIso(), narration: '', lines: [{ accountId: '', debit: '', credit: '' }, { accountId: '', debit: '', credit: '' }] });
	let ln = $state({ name: '', lender: '', amount: '', into: '', rate: '', date: todayIso() });
	let emi = $state({ loan: '', principal: '', interest: '', from: '', date: todayIso() });

	function open(m: Modal) {
		formError = null;
		ok = null;
		const first = accounts[0]?.accountId ?? '';
		if (m === 'bank') bank = { displayName: '', bankName: '', accountNumber: '', ifsc: '', holderName: '', upiId: '', opening: '', print: true };
		if (m === 'transfer') tr = { from: first, to: accounts[1]?.accountId ?? first, amount: '', date: todayIso(), note: '' };
		if (m === 'journal') {
			jr = { date: todayIso(), narration: '', lines: [{ accountId: '', debit: '', credit: '' }, { accountId: '', debit: '', credit: '' }] };
			void acc.listAccounts().then((c) => (chart = c));
		}
		if (m === 'loan') ln = { name: '', lender: '', amount: '', into: accounts.find((a) => a.kind === 'bank')?.accountId ?? first, rate: '', date: todayIso() };
		modal = m;
	}
	function openEmi(l: Loan) {
		emi = { loan: l.accountId, principal: '', interest: '', from: accounts.find((a) => a.kind === 'bank')?.accountId ?? accounts[0]?.accountId ?? '', date: todayIso() };
		formError = null;
		modal = 'emi';
	}
	const jrTotals = $derived({
		dr: jr.lines.reduce((s, l) => s + (parseRupees(l.debit) ?? 0), 0),
		cr: jr.lines.reduce((s, l) => s + (parseRupees(l.credit) ?? 0), 0)
	});
</script>

<PageHeader title="Cash & Bank" subtitle="Cash, bank accounts, transfers, cheques and loans">
	{#snippet actions()}
		{#if manage}
			<Button variant="secondary" onclick={() => open('transfer')}>Transfer money</Button>
			<Button onclick={() => open('bank')}><Icon name="plus" size={16} /> Add bank account</Button>
		{/if}
	{/snippet}
</PageHeader>

<nav class="tabs">
	<button class:on={tab === 'accounts'} onclick={() => (tab = 'accounts')}>Accounts</button>
	<button class:on={tab === 'transfers'} onclick={() => (tab = 'transfers')}>Transfers & journals</button>
	<button class:on={tab === 'cheques'} onclick={() => (tab = 'cheques')}>Cheques {#if cheques.some((c) => c.status === 'open')}<span class="pill">{cheques.filter((c) => c.status === 'open').length}</span>{/if}</button>
	<button class:on={tab === 'loans'} onclick={() => (tab = 'loans')}>Loans</button>
</nav>

{#if error}<Alert tone="danger">{error}</Alert>{/if}
{#if ok}<Alert tone="success">{ok}</Alert>{/if}

{#if tab === 'accounts'}
	<div class="grid">
		{#each accounts as a (a.accountId)}
			<article class="acct" class:cash={a.kind === 'cash'}>
				<div class="ah">
					<span class="ico"><Icon name={a.kind === 'cash' ? 'expenses' : 'bank'} /></span>
					<div>
						<h3>{a.name}</h3>
						<p>{a.kind === 'cash' ? 'Cash in hand' : [a.bankName, a.accountNumberLast4 ? `•••• ${a.accountNumberLast4}` : null].filter(Boolean).join(' · ') || 'Bank account'}</p>
					</div>
				</div>
				{#if a.balance !== undefined}<p class="bal num">{formatPaise(a.balance)}</p>{/if}
				{#if a.upiId}<p class="meta">UPI {a.upiId}</p>{/if}
				{#if app.can('reports.view_profit')}
					<button class="lnk" onclick={() => goto(`/reports?r=account_book&account=${a.accountId}`)}>View {a.kind === 'cash' ? 'cash' : 'bank'} book →</button>
				{/if}
			</article>
		{/each}
	</div>
	{#if accounts[0]?.balance !== undefined}<p class="total">Total cash & bank: <strong class="num">{formatPaise(total)}</strong></p>{/if}
	<Alert tone="info" title="Recording only">Stella keeps a record of your money. It never asks for bank passwords, UPI PINs or OTPs and cannot move money.</Alert>
{:else if tab === 'transfers'}
	<div class="row-end">
		{#if manage}<Button variant="secondary" onclick={() => open('transfer')}>Transfer money</Button>{/if}
		{#if app.can('accounting.journal')}<Button variant="secondary" onclick={() => open('journal')}>New journal entry</Button>{/if}
	</div>
	<section class="card">
		{#if journals.length === 0}
			<EmptyState icon="bank" title="No transfers or journal entries yet" text="Record cash deposits, withdrawals, bank-to-bank transfers and accounting adjustments here." />
		{:else}
			<table>
				<thead><tr><th>Date</th><th>Type</th><th>Narration</th><th>Accounts</th><th class="r">Amount</th></tr></thead>
				<tbody>
					{#each journals as j (j.id)}
						<tr>
							<td>{formatIsoDate(j.date)}</td>
							<td>{({ transfer: 'Transfer', journal: 'Journal', loan: 'Loan received', loan_payment: 'Loan repayment', cheque_bounce: 'Cheque bounced' } as Record<string, string>)[j.sourceType] ?? j.sourceType}</td>
							<td>{j.narration ?? ''}</td>
							<td class="muted">{j.lines}</td>
							<td class="r num">{formatPaise(j.amount)}</td>
						</tr>
					{/each}
				</tbody>
			</table>
		{/if}
	</section>
{:else if tab === 'cheques'}
	<section class="card">
		{#if cheques.length === 0}
			<EmptyState icon="bank" title="No cheques" text="Payments recorded with the mode Cheque appear here until you mark them cleared or bounced." />
		{:else}
			<table>
				<thead><tr><th>Date</th><th>Receipt</th><th>Party</th><th>Cheque no.</th><th>Direction</th><th class="r">Amount</th><th>Status</th><th></th></tr></thead>
				<tbody>
					{#each cheques as c (c.paymentId)}
						<tr>
							<td>{c.chequeDate ? formatIsoDate(c.chequeDate) : ''}</td>
							<td>{c.receiptNumber}</td>
							<td>{c.partyName}</td>
							<td>{c.chequeNumber ?? ''}</td>
							<td>{c.direction === 'in' ? 'Received' : 'Issued'}</td>
							<td class="r num">{formatPaise(c.amount)}</td>
							<td>{#if c.status === 'open'}<Badge tone="warning">Open</Badge>{:else if c.status === 'cleared'}<Badge tone="success">Cleared</Badge>{:else}<Badge tone="danger">Bounced</Badge>{/if}</td>
							<td class="r">
								{#if c.status === 'open' && manage}
									<button class="lnk" onclick={async () => { try { await acc.setChequeStatus(c.paymentId, 'cleared', null); await done('Cheque marked cleared'); } catch (e) { error = errorMessage(e); } }}>Cleared</button>
									<button class="lnk danger" onclick={async () => { if (!confirm('Mark this cheque bounced? The payment will be reversed and the amount will be due again.')) return; try { await acc.setChequeStatus(c.paymentId, 'bounced', null); await done('Cheque marked bounced; the amount is due again'); } catch (e) { error = errorMessage(e); } }}>Bounced</button>
								{/if}
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		{/if}
	</section>
{:else}
	<div class="row-end">{#if manage}<Button variant="secondary" onclick={() => open('loan')}>Add loan</Button>{/if}</div>
	<section class="card">
		{#if loans.length === 0}
			<EmptyState icon="bank" title="No loans" text="Record business loans and their repayments; interest goes to expenses automatically." />
		{:else}
			<table>
				<thead><tr><th>Loan</th><th>Lender</th><th>Since</th><th class="r">Rate</th><th class="r">Interest paid</th><th class="r">Outstanding</th><th></th></tr></thead>
				<tbody>
					{#each loans as l (l.accountId)}
						<tr>
							<td>{l.name}</td>
							<td>{l.lender}</td>
							<td>{formatIsoDate(l.startDate)}</td>
							<td class="r">{formatRate(l.interestRate)}</td>
							<td class="r num">{formatPaise(l.interestPaid)}</td>
							<td class="r num">{formatPaise(l.outstanding)}</td>
							<td class="r">{#if manage && l.outstanding > 0}<button class="lnk" onclick={() => openEmi(l)}>Record payment</button>{/if}</td>
						</tr>
					{/each}
				</tbody>
			</table>
		{/if}
	</section>
{/if}

<Modal open={modal === 'bank'} title="Add bank account" onclose={() => (modal = null)}>
	<form id="m-bank" class="f" onsubmit={(e) => { e.preventDefault(); void run(async () => {
		const o = parseRupees(bank.opening.replace(/^-/, ''));
		if (o === null) throw new Error();
		await createBankAccount({ displayName: bank.displayName, bankName: bank.bankName || null, accountNumber: bank.accountNumber || null, ifsc: bank.ifsc || null, holderName: bank.holderName || null, upiId: bank.upiId || null, printOnInvoice: bank.print, openingBalance: bank.opening.trim().startsWith('-') ? -o : o, openingDate: todayIso() });
		await done('Bank account added');
	}); }} novalidate>
		{#if formError}<Alert tone="danger">{formError}</Alert>{/if}
		<TextField label="Account name" bind:value={bank.displayName} required hint="e.g. SBI Current" />
		<div class="row"><TextField label="Bank name" bind:value={bank.bankName} /><TextField label="Account holder" bind:value={bank.holderName} /></div>
		<div class="row"><TextField label="Account number" bind:value={bank.accountNumber} inputmode="numeric" /><TextField label="IFSC" bind:value={bank.ifsc} maxlength={11} /></div>
		<div class="row"><TextField label="UPI ID" bind:value={bank.upiId} /><TextField label="Opening balance (₹)" bind:value={bank.opening} inputmode="decimal" hint="Use - for overdraft" /></div>
		<label class="check"><input type="checkbox" bind:checked={bank.print} /> Print these bank details on invoices</label>
	</form>
	{#snippet footer()}<Button variant="secondary" onclick={() => (modal = null)}>Cancel</Button><Button type="submit" form="m-bank" loading={busy} disabled={!bank.displayName.trim()}>Save</Button>{/snippet}
</Modal>

<Modal open={modal === 'transfer'} title="Transfer money" width={480} onclose={() => (modal = null)}>
	<form id="m-tr" class="f" onsubmit={(e) => { e.preventDefault(); void run(async () => {
		const a = parseRupees(tr.amount);
		if (!a) throw new Error('Enter the amount');
		await acc.transferMoney(tr.from, tr.to, a, tr.date, tr.note.trim() || null);
		await done('Transfer recorded');
	}); }} novalidate>
		{#if formError}<Alert tone="danger">{formError}</Alert>{/if}
		<p class="muted">Cash deposited in bank, cash withdrawn, or moved between bank accounts.</p>
		<div class="row"><SelectField label="From" bind:value={tr.from} options={accountOptions} /><SelectField label="To" bind:value={tr.to} options={accountOptions} /></div>
		<div class="row"><TextField label="Amount (₹)" bind:value={tr.amount} inputmode="decimal" /><TextField label="Date" type="date" bind:value={tr.date} /></div>
		<TextField label="Note" bind:value={tr.note} maxlength={200} placeholder="e.g. Cash deposited" />
	</form>
	{#snippet footer()}<Button variant="secondary" onclick={() => (modal = null)}>Cancel</Button><Button type="submit" form="m-tr" loading={busy}>Save transfer</Button>{/snippet}
</Modal>

<Modal open={modal === 'journal'} title="Journal entry" width={680} onclose={() => (modal = null)}>
	<form id="m-jr" class="f" onsubmit={(e) => { e.preventDefault(); void run(async () => {
		const lines = jr.lines.filter((l) => l.accountId).map((l) => ({ accountId: l.accountId, partyId: null, debit: parseRupees(l.debit) ?? 0, credit: parseRupees(l.credit) ?? 0 }));
		await acc.postJournal(jr.date, jr.narration, lines);
		await done('Journal entry posted');
	}); }} novalidate>
		{#if formError}<Alert tone="danger">{formError}</Alert>{/if}
		<div class="row"><TextField label="Date" type="date" bind:value={jr.date} /><TextField label="Narration" bind:value={jr.narration} required maxlength={200} /></div>
		<table class="jl">
			<thead><tr><th>Account</th><th class="r">Debit (₹)</th><th class="r">Credit (₹)</th></tr></thead>
			<tbody>
				{#each jr.lines as l, i (i)}
					<tr>
						<td>
							<select bind:value={l.accountId} aria-label="Account {i + 1}">
								<option value="">Choose account</option>
								{#each chart as a (a.id)}<option value={a.id}>{a.code} · {a.name} ({a.group})</option>{/each}
							</select>
						</td>
						<td><input class="r" bind:value={l.debit} inputmode="decimal" aria-label="Debit {i + 1}" /></td>
						<td><input class="r" bind:value={l.credit} inputmode="decimal" aria-label="Credit {i + 1}" /></td>
					</tr>
				{/each}
			</tbody>
			<tfoot><tr><td><button type="button" class="lnk" onclick={() => jr.lines.push({ accountId: '', debit: '', credit: '' })}>+ Add line</button></td><td class="r num">{formatPaise(jrTotals.dr)}</td><td class="r num">{formatPaise(jrTotals.cr)}</td></tr></tfoot>
		</table>
		{#if jrTotals.dr !== jrTotals.cr}<p class="warn">Debits and credits must be equal (difference {formatPaise(Math.abs(jrTotals.dr - jrTotals.cr))}).</p>{/if}
		<p class="muted">Posted entries cannot be edited. To correct one, post a reverse entry.</p>
	</form>
	{#snippet footer()}<Button variant="secondary" onclick={() => (modal = null)}>Cancel</Button><Button type="submit" form="m-jr" loading={busy} disabled={jrTotals.dr === 0 || jrTotals.dr !== jrTotals.cr || !jr.narration.trim()}>Post entry</Button>{/snippet}
</Modal>

<Modal open={modal === 'loan'} title="Add loan" width={520} onclose={() => (modal = null)}>
	<form id="m-ln" class="f" onsubmit={(e) => { e.preventDefault(); void run(async () => {
		const a = parseRupees(ln.amount);
		const r = parsePercent(ln.rate);
		if (!a || r === null) throw new Error('Check the amount and interest rate');
		await acc.createLoan({ name: ln.name, lender: ln.lender, amount: a, intoAccountId: ln.into, interestRate: r, startDate: ln.date });
		await done('Loan added');
	}); }} novalidate>
		{#if formError}<Alert tone="danger">{formError}</Alert>{/if}
		<div class="row"><TextField label="Loan name" bind:value={ln.name} required placeholder="e.g. Working capital loan" /><TextField label="Lender" bind:value={ln.lender} required /></div>
		<div class="row"><TextField label="Amount received (₹)" bind:value={ln.amount} inputmode="decimal" /><TextField label="Interest rate (% per year)" bind:value={ln.rate} inputmode="decimal" /></div>
		<div class="row"><SelectField label="Received into" bind:value={ln.into} options={accountOptions} /><TextField label="Date" type="date" bind:value={ln.date} /></div>
	</form>
	{#snippet footer()}<Button variant="secondary" onclick={() => (modal = null)}>Cancel</Button><Button type="submit" form="m-ln" loading={busy}>Save loan</Button>{/snippet}
</Modal>

<Modal open={modal === 'emi'} title="Record loan payment" width={480} onclose={() => (modal = null)}>
	<form id="m-emi" class="f" onsubmit={(e) => { e.preventDefault(); void run(async () => {
		await acc.payLoan(emi.loan, parseRupees(emi.principal) ?? 0, parseRupees(emi.interest) ?? 0, emi.from, emi.date);
		await done('Loan payment recorded');
	}); }} novalidate>
		{#if formError}<Alert tone="danger">{formError}</Alert>{/if}
		<div class="row"><TextField label="Principal (₹)" bind:value={emi.principal} inputmode="decimal" /><TextField label="Interest (₹)" bind:value={emi.interest} inputmode="decimal" /></div>
		<div class="row"><SelectField label="Paid from" bind:value={emi.from} options={accountOptions} /><TextField label="Date" type="date" bind:value={emi.date} /></div>
	</form>
	{#snippet footer()}<Button variant="secondary" onclick={() => (modal = null)}>Cancel</Button><Button type="submit" form="m-emi" loading={busy}>Save payment</Button>{/snippet}
</Modal>

<style>
	.tabs {
		display: flex;
		gap: var(--space-1);
		margin-bottom: var(--space-4);
		border-bottom: 1px solid var(--color-border);
	}
	.tabs button {
		border: 0;
		background: none;
		padding: var(--space-2) var(--space-3);
		cursor: pointer;
		color: var(--color-text-muted);
		font-weight: var(--weight-medium);
		border-bottom: 2px solid transparent;
		margin-bottom: -1px;
	}
	.tabs button.on {
		color: var(--green-900);
		border-bottom-color: var(--green-900);
	}
	.pill {
		background: var(--warning-50);
		color: var(--warning-600);
		border-radius: var(--radius-full);
		padding: 0 6px;
		font-size: var(--text-xs);
	}
	.grid {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
		gap: var(--space-4);
		margin-bottom: var(--space-4);
	}
	.acct,
	.card {
		background: var(--color-surface);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-lg);
	}
	.acct {
		padding: var(--space-5);
		display: grid;
		gap: var(--space-1);
	}
	.acct.cash {
		background: var(--lime-50);
	}
	.card {
		overflow: hidden;
	}
	.ah {
		display: flex;
		gap: var(--space-3);
		align-items: center;
		margin-bottom: var(--space-2);
	}
	.ico {
		display: inline-flex;
		padding: 8px;
		border-radius: var(--radius-md);
		background: var(--green-900);
		color: var(--lime-200);
	}
	.ah p,
	.meta,
	.muted {
		font-size: var(--text-xs);
		color: var(--color-text-muted);
	}
	.bal {
		font-size: var(--text-xl);
		font-weight: var(--weight-semibold);
	}
	.total {
		margin-bottom: var(--space-4);
		color: var(--color-text-muted);
	}
	.row-end {
		display: flex;
		justify-content: flex-end;
		gap: var(--space-2);
		margin-bottom: var(--space-3);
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
	.r {
		text-align: right;
	}
	.lnk {
		border: 0;
		background: none;
		color: var(--green-800);
		cursor: pointer;
		font-size: var(--text-sm);
		padding: 0;
		text-align: left;
		margin-left: var(--space-2);
	}
	.acct .lnk {
		margin: var(--space-2) 0 0;
	}
	.lnk.danger {
		color: var(--danger-600);
	}
	.f {
		display: grid;
		gap: var(--space-4);
	}
	.row {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: var(--space-3);
	}
	.check {
		display: flex;
		gap: var(--space-2);
		align-items: center;
	}
	.jl select,
	.jl input {
		width: 100%;
		height: var(--control-height);
		border: 1px solid var(--color-border-strong);
		border-radius: var(--radius-md);
		padding: 0 var(--space-2);
	}
	.jl td {
		padding: 4px;
	}
	.warn {
		color: var(--warning-600);
		font-size: var(--text-sm);
	}
</style>
