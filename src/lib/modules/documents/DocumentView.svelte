<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import Button from '#lib/components/Button.svelte';
	import Badge from '#lib/components/Badge.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import Modal from '#lib/components/Modal.svelte';
	import TextField from '#lib/components/TextField.svelte';
	import { errorMessage } from '#lib/services/ipc.ts';
	import { formatIsoDate, formatPaise, formatQty, formatRate } from '#lib/format/money.ts';
	import { modeLabel } from '#lib/format/labels.ts';
	import { app } from '#lib/stores/session.svelte.ts';
	import { getStates } from '#lib/stores/reference.ts';
	import { call } from '#lib/services/ipc.ts';
	import type { BusinessProfile, Document, IndianState, MoneyAccount } from '#lib/types/api.ts';
	import { listMoneyAccounts } from '#lib/modules/banking/api.ts';
	import PaymentDialog from './PaymentDialog.svelte';
	import { cancelDocument, documentUpiQr, getDocument } from './api.ts';
	import { getLogo, shareDocument, printPage, savePdf } from '#lib/services/extras.ts';
	let savedPdf = $state<string | null>(null);
	import { canSavePdf } from '#lib/services/platform.ts';
	import { KINDS } from './kinds.ts';

	interface Props {
		doc: Document;
	}
	let { doc: initial }: Props = $props();
	let doc = $derived<Document>(initial);
	const kind = $derived(KINDS[doc.docType]);
	const isSale = $derived(kind.side === 'sale');

	let biz = $state<BusinessProfile | null>(null);
	let settings = $state<Record<string, string>>({});
	let bank = $state<MoneyAccount | null>(null);
	let states = $state<IndianState[]>([]);
	let qr = $state<string | null>(null);
	let logo = $state<string | null>(null);
	const THEMES: Record<string, string> = { green: '#064734', blue: '#1d4f91', maroon: '#7a1f2b', charcoal: '#2b2f33' };
	const accent = $derived(THEMES[settings.invoice_theme ?? 'green'] ?? THEMES.green);
	const paper = $derived(settings.paper_size ?? 'A4');
	const thermal = $derived(paper === 'thermal80' || paper === 'thermal58');
	const pageCss = $derived(
		`<style>@page { size: ${paper === 'A5' ? 'A5' : paper === 'thermal80' ? '80mm auto' : paper === 'thermal58' ? '58mm auto' : 'A4'}; margin: ${thermal ? '3mm' : '12mm'}; }</style>`
	);
	const itemLines = $derived(doc.lines.filter((l) => !l.isCharge));
	const chargeLines = $derived(doc.lines.filter((l) => l.isCharge));
	async function share(channel: 'whatsapp' | 'email', reminder = false) {
		try {
			await shareDocument(doc.id, channel, reminder);
		} catch (e) {
			error = errorMessage(e);
		}
	}
	let payOpen = $state(false);
	let cancelOpen = $state(false);
	let reason = $state('');
	let busy = $state(false);
	let error = $state<string | null>(null);

	const hasTax = $derived(doc.lines.some((l) => l.gstRate > 0));
	const hasDiscount = $derived(doc.lines.some((l) => l.discountAmount > 0));
	const stateName = (c: string) => states.find((s) => s.code === c)?.name ?? c;
	const intra = $derived(doc.supplyType !== 'inter');

	// Tax summary grouped by HSN and rate, as printed on GST invoices.
	const taxRows = $derived.by(() => {
		const m = new Map<string, { hsn: string; rate: number; taxable: number; cgst: number; sgst: number; igst: number; cess: number }>();
		for (const l of doc.lines) {
			const key = `${l.hsnSac ?? ''}|${l.gstRate}`;
			const r = m.get(key) ?? { hsn: l.hsnSac ?? '—', rate: l.gstRate, taxable: 0, cgst: 0, sgst: 0, igst: 0, cess: 0 };
			r.taxable += l.taxable;
			r.cgst += l.cgst;
			r.sgst += l.sgst + l.utgst;
			r.igst += l.igst;
			r.cess += l.cess;
			m.set(key, r);
		}
		return [...m.values()];
	});

	async function loadExtras() {
		qr = doc.docType === 'sale_invoice' ? await documentUpiQr(doc.id).catch(() => null) : null;
	}

	onMount(async () => {
		states = await getStates().catch(() => []);
		try {
			[biz, settings] = await Promise.all([
				call<BusinessProfile>('get_business_profile'),
				call<Record<string, string>>('get_settings')
			]);
			if (settings.print_bank_account && isSale) {
				const accts = await listMoneyAccounts().catch(() => []);
				bank = accts.find((a) => a.accountId === settings.print_bank_account) ?? null;
			}
			logo = await getLogo().catch(() => null);
		} catch {
			/* printing extras are optional */
		}
		await loadExtras();
	});

	async function reload() {
		doc = await getDocument(doc.id);
		await loadExtras();
	}

	async function doCancel(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		error = null;
		try {
			doc = await cancelDocument(doc.id, reason);
			cancelOpen = false;
		} catch (err) {
			error = errorMessage(err);
		} finally {
			busy = false;
		}
	}

	const canModify = $derived(app.can(isSale ? 'sales.modify_posted' : 'purchases.modify_posted'));
	const canCreate = $derived(app.can(isSale ? 'sales.create' : 'purchases.create'));
	const backHref = $derived(isSale ? `/sales?tab=${doc.docType}` : `/purchases?tab=${doc.docType}`);
	const converted = $derived(doc.derived.filter((d) => d.status === 'issued' && !['sale_return', 'purchase_return'].includes(d.docType)));
</script>

<svelte:head>{@html pageCss}</svelte:head>

<div class="wrap">
	<header class="top">
		<div>
			<a class="back" href={backHref}>← {isSale ? 'Sales' : 'Purchases'}</a>
			<h1>
				{kind.label} #{doc.docNumber}
				{#if doc.status === 'cancelled'}<Badge tone="danger">Cancelled</Badge>
				{:else if kind.payable && doc.balance === 0}<Badge tone="success">Paid</Badge>
				{:else if kind.payable && doc.paid > 0}<Badge tone="warning">Partly paid</Badge>
				{:else if kind.payable}<Badge>Unpaid</Badge>
				{:else if converted.length > 0}<Badge tone="brand">Converted</Badge>
				{:else}<Badge>Open</Badge>{/if}
			</h1>
		</div>
		<div class="acts">
			{#if doc.status === 'issued' && kind.payable && doc.balance > 0 && doc.partyId && app.can('payments.record')}
				<Button onclick={() => (payOpen = true)}>{isSale ? 'Receive payment' : 'Make payment'}</Button>
			{/if}
			{#if doc.status === 'issued' && canCreate}
				{#each kind.conversions as c (c.to)}
					{#if !(converted.length > 0 && !['sale_return', 'purchase_return'].includes(c.to))}
						<Button variant="secondary" onclick={() => goto(`/documents/new?type=${c.to}&from=${doc.id}`)}>{c.label}</Button>
					{/if}
				{/each}
			{/if}
			{#if doc.status === 'issued' && canModify}
				<Button variant="secondary" onclick={() => { reason = ''; error = null; cancelOpen = true; }}>Cancel</Button>
			{/if}
			{#if doc.status === 'issued'}
				<Button variant="secondary" onclick={() => share('whatsapp', kind.payable && doc.balance > 0 && isSale)}>WhatsApp{kind.payable && doc.balance > 0 && isSale ? ' reminder' : ''}</Button>
				<Button variant="secondary" onclick={() => share('email')}>Email</Button>
			{/if}
			{#if canSavePdf}<Button variant="secondary" onclick={async () => { try { savedPdf = await savePdf(`${kind.label} ${doc.docNumber} ${doc.partyName}`, paper); } catch (e) { error = errorMessage(e); } }}>Save PDF</Button>{/if}
			<Button onclick={() => printPage(paper).catch((e) => (error = errorMessage(e)))}>Print</Button>
		</div>
	</header>
	{#if error && !cancelOpen}<Alert tone="danger">{error}</Alert>{/if}
	{#if savedPdf}<Alert tone="success">Saved {savedPdf}</Alert>{/if}
	<p class="hint">WhatsApp and email open with a prepared message for you to review and send. To attach the invoice, save it as a PDF first ({canSavePdf ? 'Save PDF' : 'Print → Microsoft Print to PDF'}).</p>

	{#if doc.status === 'cancelled'}
		<Alert tone="danger" title="Cancelled">
			Reason: {doc.cancelReason}. {kind.posts ? 'Its accounting and stock were reversed; ' : ''}the number stays used.
		</Alert>
	{/if}
	{#if doc.source}
		<p class="link">Created from {KINDS[doc.source.docType].label.toLowerCase()} <a href="/documents/{doc.source.id}">#{doc.source.docNumber}</a></p>
	{/if}
	{#if doc.derived.length > 0}
		<p class="link">
			Linked:
			{#each doc.derived as d, i (d.id)}{i > 0 ? ', ' : ''}<a href="/documents/{d.id}">{KINDS[d.docType].label} #{d.docNumber}</a>{d.status === 'cancelled' ? ' (cancelled)' : ''}{/each}
		</p>
	{/if}

	{#if thermal}
		<article class="receipt selectable" class:w58={paper === 'thermal58'}>
			<div class="c">
				{#if logo}<img src={logo} alt="" class="rlogo" />{/if}
				<strong>{biz?.name ?? app.session?.business?.name}</strong>
				{#if biz?.addressLine1}<span>{biz.addressLine1}</span>{/if}
				{#if biz?.phone}<span>Ph: {biz.phone}</span>{/if}
				{#if biz?.gstin}<span>GSTIN: {biz.gstin}</span>{/if}
				<span class="rt">{kind.printTitle(biz?.gstRegistration === 'regular')}</span>
			</div>
			<div class="rrow"><span>No. {doc.docNumber}</span><span>{formatIsoDate(doc.docDate)}</span></div>
			<div class="rrow"><span>{doc.partyName}</span></div>
			<hr />
			{#each doc.lines as l, i (i)}
				<div class="ritem">
					<span>{l.itemName}{l.batchNo ? ` (${l.batchNo})` : ''}</span>
					<div class="rrow"><span>{l.isCharge ? '' : `${formatQty(l.qty)} × ${formatPaise(l.unitPrice)}`}</span><span class="num">{formatPaise(l.total)}</span></div>
				</div>
			{/each}
			<hr />
			{#if doc.totals.discount}<div class="rrow"><span>Discount</span><span class="num">−{formatPaise(doc.totals.discount)}</span></div>{/if}
			<div class="rrow"><span>Taxable</span><span class="num">{formatPaise(doc.totals.taxable)}</span></div>
			{#if doc.totals.cgst}<div class="rrow"><span>CGST</span><span class="num">{formatPaise(doc.totals.cgst)}</span></div>{/if}
			{#if doc.totals.sgst + doc.totals.utgst}<div class="rrow"><span>{doc.totals.utgst ? 'UTGST' : 'SGST'}</span><span class="num">{formatPaise(doc.totals.sgst + doc.totals.utgst)}</span></div>{/if}
			{#if doc.totals.igst}<div class="rrow"><span>IGST</span><span class="num">{formatPaise(doc.totals.igst)}</span></div>{/if}
			{#if doc.totals.roundOff}<div class="rrow"><span>Round off</span><span class="num">{formatPaise(doc.totals.roundOff)}</span></div>{/if}
			<div class="rrow big"><span>TOTAL</span><span class="num">{formatPaise(doc.totals.grandTotal)}</span></div>
			{#if kind.payable}<div class="rrow"><span>Paid</span><span class="num">{formatPaise(doc.paid)}</span></div><div class="rrow"><span>Balance</span><span class="num">{formatPaise(doc.balance)}</span></div>{/if}
			{#if qr}<div class="c rqr">{@html qr}<span>Scan to pay</span></div>{/if}
			<div class="c"><span>{settings.invoice_footer || 'Thank you! Visit again.'}</span></div>
		</article>
	{:else}
	<article class="paper selectable" class:a5={paper === 'A5'} style:--inv-accent={accent}>
		<div class="phead">
			{#if logo}<img src={logo} alt="" class="logo" />{/if}
			<div class="from">
				<h2>{biz?.name ?? app.session?.business?.name}</h2>
				{#if biz?.addressLine1}<p>{biz.addressLine1}{biz.addressLine2 ? `, ${biz.addressLine2}` : ''}</p>{/if}
				{#if biz?.city || biz?.pincode}<p>{biz?.city ?? ''} {biz?.pincode ?? ''}</p>{/if}
				{#if biz}<p>State: {stateName(biz.stateCode)} ({biz.stateCode})</p>{/if}
				{#if biz?.phone}<p>Phone: {biz.phone}</p>{/if}
				{#if biz?.gstin}<p class="strong">GSTIN: {biz.gstin}</p>{/if}
			</div>
			<div class="right">
				<p class="doc">{kind.printTitle(biz?.gstRegistration === 'regular')}</p>
				<p>No. <strong>{doc.docNumber}</strong></p>
				<p>Date: {formatIsoDate(doc.docDate)}</p>
				{#if doc.dueDate}<p>Due: {formatIsoDate(doc.dueDate)}</p>{/if}
				{#if doc.refNumber}<p>{kind.refLabel ?? 'Ref'}: {doc.refNumber}</p>{/if}
				{#if doc.source}<p>Against: {doc.source.docNumber}</p>{/if}
			</div>
		</div>
		<div class="parties">
			<div>
				<span class="lbl">{isSale ? 'Bill to' : 'Supplier'}</span>
				<strong>{doc.partyName}</strong>
				{#if doc.billingAddress}<span>{doc.billingAddress}</span>{/if}
				{#if doc.partyPhone}<span>Phone: {doc.partyPhone}</span>{/if}
				{#if doc.partyGstin}<span>GSTIN: {doc.partyGstin}</span>{/if}
			</div>
			<div>
				<span class="lbl">Place of supply</span>
				<span>{stateName(doc.placeOfSupply)} ({doc.placeOfSupply})</span>
				<span class="muted">{intra ? 'Intra-state' : 'Inter-state'}</span>
			</div>
		</div>
		<table class="items">
			<thead>
				<tr>
					<th>#</th><th>Item</th><th>HSN/SAC</th><th class="r">Qty</th><th class="r">Rate</th>
					{#if hasDiscount}<th class="r">Disc.</th>{/if}
					{#if hasTax}<th class="r">GST</th>{/if}
					<th class="r">Amount</th>
				</tr>
			</thead>
			<tbody>
				{#each itemLines as l, i (i)}
					<tr>
						<td>{i + 1}</td>
						<td>{l.itemName}{#if l.batchNo}<span class="sub">Batch {l.batchNo}{l.expiryDate ? ` · Exp ${formatIsoDate(l.expiryDate)}` : ''}</span>{/if}</td>
						<td>{l.hsnSac ?? ''}</td>
						<td class="r num">{formatQty(l.qty)} {l.unitCode}</td>
						<td class="r num">{formatPaise(l.unitPrice)}{l.priceIncludesTax ? '*' : ''}</td>
						{#if hasDiscount}<td class="r num">{l.discountAmount ? formatPaise(l.discountAmount) : ''}</td>{/if}
						{#if hasTax}<td class="r num">{formatRate(l.gstRate)}</td>{/if}
						<td class="r num">{formatPaise(l.total)}</td>
					</tr>
				{/each}
			</tbody>
			{#if chargeLines.length}
				<tbody class="chg">
					{#each chargeLines as l, i (i)}
						<tr>
							<td></td>
							<td>{l.itemName}</td>
							<td>{l.hsnSac ?? ''}</td>
							<td></td>
							<td class="r num">{formatPaise(l.unitPrice)}</td>
							{#if hasDiscount}<td></td>{/if}
							{#if hasTax}<td class="r num">{formatRate(l.gstRate)}</td>{/if}
							<td class="r num">{formatPaise(l.total)}</td>
						</tr>
					{/each}
				</tbody>
			{/if}
		</table>
		{#if doc.lines.some((l) => l.priceIncludesTax)}<p class="fine">* Rate includes GST</p>{/if}

		<div class="lower">
			<div class="left">
				{#if hasTax}
					<table class="tax">
						<thead>
							<tr>
								<th>HSN/SAC</th><th class="r">Taxable</th><th class="r">Rate</th>
								{#if intra}<th class="r">CGST</th><th class="r">SGST/UTGST</th>{:else}<th class="r">IGST</th>{/if}
								{#if doc.totals.cess}<th class="r">Cess</th>{/if}
							</tr>
						</thead>
						<tbody>
							{#each taxRows as t (t.hsn + t.rate)}
								<tr>
									<td>{t.hsn}</td><td class="r num">{formatPaise(t.taxable)}</td><td class="r">{formatRate(t.rate)}</td>
									{#if intra}<td class="r num">{formatPaise(t.cgst)}</td><td class="r num">{formatPaise(t.sgst)}</td>{:else}<td class="r num">{formatPaise(t.igst)}</td>{/if}
									{#if doc.totals.cess}<td class="r num">{formatPaise(t.cess)}</td>{/if}
								</tr>
							{/each}
						</tbody>
					</table>
				{/if}
				<p class="words"><span class="lbl">Amount in words</span>{doc.amountInWords}</p>
				{#if bank && doc.docType === 'sale_invoice'}
					<div class="bank">
						<div>
							<span class="lbl">Bank details</span>
							<span>{bank.bankName ?? bank.name}</span>
							{#if bank.accountNumber}<span>A/c: {bank.accountNumber}</span>{/if}
							{#if bank.ifsc}<span>IFSC: {bank.ifsc}</span>{/if}
							{#if bank.holderName}<span>Name: {bank.holderName}</span>{/if}
							{#if bank.upiId}<span>UPI: {bank.upiId}</span>{/if}
						</div>
						{#if qr}
							<div class="qr">
								<!-- SVG generated locally by Stella from the UPI ID; contains no user HTML. -->
								{@html qr}
								<span>Scan to pay {formatPaise(doc.balance)}</span>
							</div>
						{/if}
					</div>
				{/if}
			</div>
			<dl class="sum">
				{#if doc.totals.discount - doc.extraDiscount}<dt>Item discounts</dt><dd class="num">−{formatPaise(doc.totals.discount - doc.extraDiscount)}</dd>{/if}
				{#if doc.extraDiscount}<dt>Discount on bill</dt><dd class="num">−{formatPaise(doc.extraDiscount)}</dd>{/if}
				<dt>Taxable value</dt><dd class="num">{formatPaise(doc.totals.taxable)}</dd>
				{#if doc.totals.cgst}<dt>CGST</dt><dd class="num">{formatPaise(doc.totals.cgst)}</dd>{/if}
				{#if doc.totals.sgst}<dt>SGST</dt><dd class="num">{formatPaise(doc.totals.sgst)}</dd>{/if}
				{#if doc.totals.utgst}<dt>UTGST</dt><dd class="num">{formatPaise(doc.totals.utgst)}</dd>{/if}
				{#if doc.totals.igst}<dt>IGST</dt><dd class="num">{formatPaise(doc.totals.igst)}</dd>{/if}
				{#if doc.totals.cess}<dt>Cess</dt><dd class="num">{formatPaise(doc.totals.cess)}</dd>{/if}
				{#if doc.totals.roundOff}<dt>Round off</dt><dd class="num">{formatPaise(doc.totals.roundOff)}</dd>{/if}
				<dt class="g">Total</dt><dd class="g num">{formatPaise(doc.totals.grandTotal)}</dd>
				{#if kind.payable}
					<dt>{isSale ? 'Received' : 'Paid'}</dt><dd class="num">{formatPaise(doc.paid)}</dd>
					<dt>Balance</dt><dd class="num">{formatPaise(doc.balance)}</dd>
				{/if}
			</dl>
		</div>

		<div class="foot">
			<div class="terms">
				{#if doc.notes}<p><span class="lbl">Notes</span>{doc.notes}</p>{/if}
				{#if settings.invoice_terms && isSale}<p class="pre"><span class="lbl">Terms & conditions</span>{settings.invoice_terms}</p>{/if}
			</div>
			<div class="sign">
				<span>For {biz?.name ?? app.session?.business?.name}</span>
				<span class="line"></span>
				<span>{settings.signature_name || 'Authorised signatory'}</span>
			</div>
		</div>
		{#if settings.invoice_footer}<p class="footer-note">{settings.invoice_footer}</p>{/if}
	</article>
	{/if}

	{#if doc.payments.length > 0}
		<section class="card">
			<h3>Payments</h3>
			<table>
				<thead><tr><th>Receipt</th><th>Date</th><th>Mode</th><th>Reference</th><th class="r">Amount</th></tr></thead>
				<tbody>
					{#each doc.payments as p (p.id)}
						<tr><td>{p.receiptNumber}</td><td>{formatIsoDate(p.paymentDate)}</td><td>{modeLabel(p.mode)}</td><td>{p.reference ?? ''}</td><td class="r num">{formatPaise(p.amount)}</td></tr>
					{/each}
				</tbody>
			</table>
		</section>
	{/if}
</div>

{#if doc.partyId}
	<PaymentDialog
		open={payOpen}
		direction={isSale ? 'in' : 'out'}
		partyId={doc.partyId}
		partyName={doc.partyName}
		suggested={doc.balance}
		documentId={doc.id}
		onclose={() => (payOpen = false)}
		onsaved={async () => { payOpen = false; await reload(); }}
	/>
{/if}

<Modal open={cancelOpen} title="Cancel {kind.label.toLowerCase()} #{doc.docNumber}?" width={460} onclose={() => (cancelOpen = false)}>
	<form id="cancel-form" class="cf" onsubmit={doCancel} novalidate>
		{#if error}<Alert tone="danger">{error}</Alert>{/if}
		<p>
			{kind.posts ? 'This reverses it in your accounts and stock. ' : ''}It stays in your records marked cancelled, and its number is not reused.
		</p>
		{#if doc.paid > 0 && kind.payable}<Alert tone="warning">{formatPaise(doc.paid)} already {isSale ? 'received' : 'paid'} stays on {doc.partyName}'s account as an advance.</Alert>{/if}
		<TextField label="Reason" bind:value={reason} required maxlength={200} />
	</form>
	{#snippet footer()}
		<Button variant="secondary" onclick={() => (cancelOpen = false)}>Keep it</Button>
		<Button variant="danger" type="submit" form="cancel-form" loading={busy} disabled={!reason.trim()}>Cancel {kind.label.toLowerCase()}</Button>
	{/snippet}
</Modal>

<style>
	.wrap {
		display: grid;
		gap: var(--space-4);
		max-width: 980px;
	}
	.top {
		display: flex;
		justify-content: space-between;
		align-items: flex-end;
		gap: var(--space-4);
		flex-wrap: wrap;
	}
	.back {
		font-size: var(--text-sm);
		text-decoration: none;
	}
	h1 {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}
	.acts {
		display: flex;
		gap: var(--space-2);
		flex-wrap: wrap;
	}
	.link {
		font-size: var(--text-sm);
		color: var(--color-text-muted);
	}
	.paper,
	.card {
		background: var(--color-surface);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-lg);
		padding: var(--space-6);
	}
	.card {
		padding: var(--space-4);
	}
	.phead {
		display: flex;
		justify-content: space-between;
		gap: var(--space-6);
		padding-bottom: var(--space-4);
		border-bottom: 2px solid var(--inv-accent, var(--green-900));
		align-items: flex-start;
	}
	.logo {
		max-height: 64px;
		max-width: 140px;
		object-fit: contain;
		margin-right: var(--space-4);
	}
	.from {
		flex: 1;
	}
	.from h2 {
		color: var(--inv-accent, var(--green-900));
		margin-bottom: 2px;
	}
	.phead p {
		font-size: var(--text-sm);
		color: var(--gray-600);
	}
	.strong {
		font-weight: var(--weight-semibold);
		color: var(--gray-800) !important;
	}
	.right {
		text-align: right;
	}
	.doc {
		font-weight: var(--weight-bold);
		letter-spacing: 0.06em;
		color: var(--inv-accent, var(--green-900)) !important;
		font-size: var(--text-md) !important;
		margin-bottom: var(--space-1);
	}
	.parties {
		display: grid;
		grid-template-columns: 2fr 1fr;
		gap: var(--space-4);
		padding: var(--space-4) 0;
		font-size: var(--text-sm);
	}
	.parties div {
		display: grid;
		align-content: start;
	}
	@media print {
		.lbl {
			color: #56615c !important;
		}
	}
	.lbl {
		display: block;
		font-size: var(--text-xs);
		text-transform: uppercase;
		letter-spacing: 0.05em;
		color: var(--color-text-subtle);
		margin-bottom: 2px;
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
		padding: var(--space-2);
		background: var(--lime-50);
		color: var(--green-900);
		font-weight: var(--weight-semibold);
	}
	td {
		padding: var(--space-2);
		border-bottom: 1px solid var(--gray-100);
	}
	.tax th,
	.tax td {
		font-size: var(--text-xs);
		padding: 4px var(--space-2);
	}
	.r {
		text-align: right;
	}
	.fine {
		font-size: var(--text-xs);
		color: var(--color-text-subtle);
		margin-top: var(--space-1);
	}
	.lower {
		display: grid;
		grid-template-columns: 1fr 280px;
		gap: var(--space-6);
		margin-top: var(--space-4);
	}
	.left {
		display: grid;
		gap: var(--space-3);
		align-content: start;
	}
	.words {
		font-size: var(--text-sm);
		font-weight: var(--weight-medium);
	}
	.bank {
		display: flex;
		gap: var(--space-4);
		justify-content: space-between;
		font-size: var(--text-sm);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-md);
		padding: var(--space-3);
	}
	.bank > div:first-child {
		display: grid;
	}
	.qr {
		display: grid;
		justify-items: center;
		font-size: var(--text-xs);
		color: var(--color-text-muted);
	}
	.qr :global(svg) {
		width: 110px;
		height: 110px;
	}
	.sum {
		display: grid;
		grid-template-columns: 1fr auto;
		gap: var(--space-1) var(--space-6);
		margin: 0;
		align-content: start;
	}
	dt {
		color: var(--color-text-muted);
	}
	dd {
		margin: 0;
		text-align: right;
	}
	.g {
		font-weight: var(--weight-bold);
		color: var(--inv-accent, var(--green-900));
		font-size: var(--text-md);
		padding-top: var(--space-2);
		border-top: 1px solid var(--color-border);
	}
	.foot {
		display: flex;
		justify-content: space-between;
		gap: var(--space-6);
		margin-top: var(--space-6);
		font-size: var(--text-sm);
	}
	.terms {
		display: grid;
		gap: var(--space-2);
		color: var(--gray-600);
	}
	.pre {
		white-space: pre-line;
	}
	.sign {
		display: grid;
		justify-items: end;
		gap: var(--space-2);
		min-width: 200px;
	}
	.sign .line {
		width: 180px;
		height: 40px;
		border-bottom: 1px solid var(--gray-400);
	}
	.footer-note {
		margin-top: var(--space-4);
		text-align: center;
		font-size: var(--text-xs);
		color: var(--color-text-subtle);
	}
	h3 {
		margin-bottom: var(--space-2);
	}
	.hint {
		font-size: var(--text-xs);
		color: var(--color-text-subtle);
	}
	td .sub {
		display: block;
		font-size: var(--text-xs);
		color: var(--color-text-muted);
	}
	.chg td {
		color: var(--gray-600);
	}
	.paper.a5 {
		max-width: 620px;
		font-size: 12px;
	}
	.receipt {
		width: 80mm;
		background: #fff;
		border: 1px solid var(--color-border);
		padding: 10px;
		font-family: var(--font-mono);
		font-size: 11px;
		display: grid;
		gap: 3px;
	}
	.receipt.w58 {
		width: 58mm;
		font-size: 10px;
	}
	.receipt .c {
		display: grid;
		justify-items: center;
		text-align: center;
	}
	.rlogo {
		max-height: 40px;
		max-width: 120px;
	}
	.rt {
		font-weight: 700;
		margin-top: 4px;
	}
	.rrow {
		display: flex;
		justify-content: space-between;
		gap: 6px;
	}
	.rrow.big {
		font-weight: 700;
		font-size: 13px;
		border-top: 1px dashed #000;
		padding-top: 3px;
	}
	.receipt hr {
		border: 0;
		border-top: 1px dashed #000;
		width: 100%;
	}
	.rqr :global(svg) {
		width: 100px;
		height: 100px;
	}
	.cf {
		display: grid;
		gap: var(--space-4);
	}
	@media print {
		.top,
		.card,
		.link,
		:global(.alert) {
			display: none !important;
		}
		.paper,
		.receipt {
			border: 0;
			padding: 0;
		}
		.hint {
			display: none;
		}
	}
</style>
