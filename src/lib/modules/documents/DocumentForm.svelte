<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import Autocomplete from '#lib/components/Autocomplete.svelte';
	import TextField from '#lib/components/TextField.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	import Button from '#lib/components/Button.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import { errorMessage } from '#lib/services/ipc.ts';
	import { parsePercent, parseQty, parseRupees, percentText, qtyText, rupeesText } from '#lib/format/input.ts';
	import { formatPaise, formatQty, formatRate, todayIso } from '#lib/format/money.ts';
	import { GST_RATES, PAYMENT_MODES } from '#lib/format/labels.ts';
	import { getStates, getUnits } from '#lib/stores/reference.ts';
	import { app } from '#lib/stores/session.svelte.ts';
	import { listParties, getParty } from '#lib/modules/parties/api.ts';
	import { listItems } from '#lib/modules/items/api.ts';
	import { listMoneyAccounts } from '#lib/modules/banking/api.ts';
	import PartyForm from '#lib/modules/parties/PartyForm.svelte';
	import type { Batch, DocType, Document, DocumentInput, IndianState, ItemRow, MoneyAccount, Party, PartyRow, PaymentMode, Preview, Unit, Warehouse } from '#lib/types/api.ts';
	import { itemBatches, listWarehouses } from '#lib/modules/stock/api.ts';
	import { createDocument, getDocument, previewDocument } from './api.ts';
	import { KINDS } from './kinds.ts';
	import { modKey } from '#lib/services/platform.ts';

	interface Props {
		docType: DocType;
		/** Create from this document (estimate → invoice, invoice → return…). */
		sourceId?: string | null;
	}
	let { docType, sourceId = null }: Props = $props();
	const kind = $derived(KINDS[docType]);
	const isSale = $derived(kind.side === 'sale');

	interface Line {
		key: number;
		itemId: string | null;
		itemName: string;
		hsnSac: string;
		unitCode: string;
		qty: string;
		price: string;
		incl: boolean;
		discount: string;
		gstRate: string;
		cessRate: number;
		stock: number | null;
		trackBatches: boolean;
		batchNo: string;
		expiry: string;
		batches: Batch[];
	}

	interface Charge {
		key: number;
		name: string;
		amount: string;
		gstRate: string;
	}

	let nextKey = 1;
	const blankLine = (): Line => ({
		key: nextKey++, itemId: null, itemName: '', hsnSac: '', unitCode: 'PCS', qty: '1', price: '', incl: false,
		discount: '', gstRate: '0', cessRate: 0, stock: null, trackBatches: false, batchNo: '', expiry: '', batches: []
	});

	let states = $state<IndianState[]>([]);
	let units = $state<Unit[]>([]);
	let banks = $state<MoneyAccount[]>([]);
	let party = $state<Party | null>(null);
	let partyText = $state('');
	let cashSale = $state(false);
	let docDate = $state(todayIso());
	let dueDate = $state('');
	let placeOfSupply = $state('');
	let lines = $state<Line[]>([blankLine()]);
	let roundOff = $state(true);
	let notes = $state('');
	let received = $state('');
	let mode = $state<PaymentMode>('cash');
	let bankAccountId = $state('');
	let reference = $state('');
	let preview = $state<Preview | null>(null);
	let refNumber = $state('');
	let extraDiscount = $state('');
	let charges = $state<Charge[]>([]);
	let warehouses = $state<Warehouse[]>([]);
	let warehouseId = $state('');
	const incoming = $derived(KINDS[docType].side === 'purchase' ? docType !== 'purchase_return' : docType === 'sale_return');
	let source = $state<Document | null>(null);
	let previewError = $state<string | null>(null);
	let saveError = $state<string | null>(null);
	let busy = $state(false);
	let partyFormOpen = $state(false);
	let newPartyName = $state('');

	// Sales: only regular GST businesses charge GST. Purchases: always record the supplier's GST.
	const chargesGst = $derived(!isSale || app.session?.business?.gstRegistration === 'regular');
	const canReceive = $derived(app.can('payments.record') && kind.payable);

	onMount(async () => {
		[states, units] = await Promise.all([getStates().catch(() => []), getUnits().catch(() => [])]);
		if (kind.posts) {
			warehouses = await listWarehouses().catch(() => []);
			warehouseId = warehouses.find((w) => w.isDefault)?.id ?? '';
		}
		if (sourceId) {
			try {
				source = await getDocument(sourceId);
				if (source.partyId) pickParty({ id: source.partyId, name: source.partyName, partyType: 'customer', phone: null, gstin: null, balance: 0 });
				else useCashSale();
				placeOfSupply = source.placeOfSupply;
				notes = source.notes ?? '';
				lines = source.lines.filter((l) => !l.isCharge).map((l) => ({
					key: nextKey++, itemId: l.itemId, itemName: l.itemName, hsnSac: l.hsnSac ?? '', unitCode: l.unitCode,
					qty: qtyText(l.qty), price: rupeesText(l.unitPrice), incl: l.priceIncludesTax,
					discount: l.discountPercent ? percentText(l.discountPercent) : '', gstRate: String(l.gstRate), cessRate: l.cessRate, stock: null,
					trackBatches: !!l.batchNo, batchNo: l.batchNo ?? '', expiry: l.expiryDate ?? '', batches: []
				}));
				for (const l of lines) if (l.itemId && l.trackBatches) l.batches = await itemBatches(l.itemId).catch(() => []);
				charges = source.lines.filter((l) => l.isCharge).map((l) => ({ key: nextKey++, name: l.itemName, amount: rupeesText(l.unitPrice), gstRate: String(l.gstRate) }));
			} catch (e) {
				saveError = errorMessage(e);
			}
		}
		if (canReceive) {
			banks = (await listMoneyAccounts().catch(() => [])).filter((a) => a.kind === 'bank');
			bankAccountId = banks[0]?.accountId ?? '';
		}
	});

	function pickParty(p: PartyRow) {
		void getParty(p.id).then((full) => {
			party = full;
			partyText = full.name;
			cashSale = false;
			placeOfSupply = full.stateCode ?? '';
			if (full.creditDays != null && full.creditDays > 0) {
				const d = new Date(docDate);
				d.setDate(d.getDate() + full.creditDays);
				dueDate = d.toISOString().slice(0, 10);
			}
		});
	}

	function useCashSale() {
		party = null;
		cashSale = true;
		partyText = isSale ? 'Cash Sale' : 'Cash Purchase';
		placeOfSupply = '';
		dueDate = '';
	}

	function pickItem(line: Line, it: ItemRow) {
		line.itemId = it.id;
		line.itemName = it.name;
		line.unitCode = it.unitCode;
		line.price = rupeesText(isSale ? it.salePrice : (it.purchasePrice ?? 0));
		line.incl = isSale ? it.salePriceIncludesTax : false;
		line.hsnSac = line.hsnSac || '';
		line.gstRate = String(it.gstRate);
		line.stock = it.trackStock ? it.stockQty : null;
		line.hsnSac = it.hsnSac ?? line.hsnSac;
		line.trackBatches = it.trackBatches;
		line.batchNo = '';
		line.expiry = '';
		line.batches = [];
		if (it.trackBatches) {
			void itemBatches(it.id).then((b) => {
				line.batches = b;
				const first = b.find((x) => x.qty > 0);
				if (!incoming && first) line.batchNo = first.batchNo;
			});
		}
		if (lines[lines.length - 1] === line) lines.push(blankLine());
	}

	function removeLine(key: number) {
		lines = lines.filter((l) => l.key !== key);
		if (lines.length === 0) lines = [blankLine()];
	}

	// Build the request from typed text. Lines with no item name are ignored.
	function buildInput(): { input: DocumentInput | null; problem: string | null } {
		const out = [];
		for (const [i, l] of lines.entries()) {
			if (!l.itemName.trim()) continue;
			const qty = parseQty(l.qty);
			const price = parseRupees(l.price);
			const disc = parsePercent(l.discount);
			if (!qty || price === null || disc === null) return { input: null, problem: `Line ${i + 1}: check quantity, price and discount` };
			out.push({
				itemId: l.itemId,
				itemName: l.itemName,
				hsnSac: l.hsnSac.trim() || null,
				unitCode: l.unitCode,
				qty,
				unitPrice: price,
				priceIncludesTax: l.incl,
				discountPercent: disc,
				gstRate: Number(l.gstRate),
				cessRate: l.cessRate,
				batchNo: l.trackBatches ? l.batchNo.trim() || null : null,
				expiryDate: l.trackBatches && incoming ? l.expiry || null : null
			});
		}
		for (const ch of charges) {
			if (!ch.name.trim()) continue;
			const amt = parseRupees(ch.amount);
			if (!amt) return { input: null, problem: `Charge "${ch.name}": enter the amount` };
			out.push({
				itemId: null, itemName: ch.name.trim(), hsnSac: null, unitCode: 'OTH', qty: 1000, unitPrice: amt,
				priceIncludesTax: false, discountPercent: 0, gstRate: chargesGst ? Number(ch.gstRate) : 0, cessRate: 0, isCharge: true
			});
		}
		const extra = parsePercent(extraDiscount);
		if (extra === null) return { input: null, problem: 'Check the discount on the bill' };
		if (out.length === 0) return { input: null, problem: null };
		const rcv = parseRupees(received);
		if (rcv === null) return { input: null, problem: 'Check the received amount' };
		return {
			input: {
				partyId: party?.id ?? null,
				partyName: party ? null : isSale ? 'Cash Sale' : 'Cash Purchase',
				placeOfSupply: placeOfSupply || null,
				docDate,
				dueDate: dueDate || null,
				refNumber: refNumber.trim() || null,
				sourceDocId: sourceId,
				lines: out,
				extraDiscountPercent: extra,
				warehouseId: warehouseId || null,
				roundOff,
				notes: notes.trim() || null,
				received: kind.payable && rcv > 0 ? { amount: rcv, mode, bankAccountId: mode === 'cash' ? null : bankAccountId || null, reference: reference.trim() || null } : null
			},
			problem: null
		};
	}

	// Live totals: every change asks Rust to calculate (debounced). The UI never calculates tax.
	let seq = 0;
	$effect(() => {
		const { input, problem } = buildInput();
		const mine = ++seq;
		if (!input) {
			preview = null;
			previewError = problem;
			return;
		}
		const t = setTimeout(async () => {
			try {
				const p = await previewDocument(docType, { ...input, received: null });
				if (mine === seq) {
					preview = p;
					previewError = null;
				}
			} catch (e) {
				if (mine === seq) previewError = errorMessage(e);
			}
		}, 120);
		return () => clearTimeout(t);
	});

	const grand = $derived(preview?.totals.grandTotal ?? 0);
	const rcvPaise = $derived(parseRupees(received) ?? 0);

	function receiveFull() {
		received = rupeesText(grand);
	}

	async function save() {
		const { input, problem } = buildInput();
		if (!input) {
			saveError = problem ?? 'Add at least one item';
			return;
		}
		if (!party && !cashSale) {
			saveError = `Choose the ${kind.partyLabel.toLowerCase()}`;
			return;
		}
		busy = true;
		saveError = null;
		try {
			const doc = await createDocument(docType, input);
			await goto(`/documents/${doc.id}`);
		} catch (e) {
			saveError = errorMessage(e);
		} finally {
			busy = false;
		}
	}

	function onkeydown(e: KeyboardEvent) {
		if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') {
			e.preventDefault();
			void save();
		}
	}

	const stateName = (code: string) => states.find((s) => s.code === code)?.name ?? code;
</script>

<svelte:window {onkeydown} />

<div class="inv">
	<header class="top">
		<div>
			<h1>New {kind.label.toLowerCase()}</h1>
			<p class="sub">
				{#if source}From {KINDS[source.docType].label.toLowerCase()} #{source.docNumber} · {/if}
				{#if docType === 'sale_invoice'}{chargesGst ? 'Tax invoice' : 'Bill of supply (no GST charged)'} · {/if}
				{kind.posts ? 'Updates stock and accounts' : 'Does not change stock or accounts'} · number is assigned when you save
			</p>
		</div>
		<div class="acts">
			<Button variant="secondary" onclick={() => history.back()}>Cancel</Button>
			<Button onclick={save} loading={busy}>Save <kbd>{modKey} S</kbd></Button>
		</div>
	</header>

	{#if saveError}<Alert tone="danger">{saveError}</Alert>{/if}

	<section class="card head">
		<div class="party">
			<Autocomplete
				label={kind.partyLabel}
				placeholder="Search {kind.partyLabel.toLowerCase()} or type a new name"
				bind:text={partyText}
				search={(q) => listParties(q)}
				onpick={pickParty}
			>
				{#snippet row(p: PartyRow)}
					<span class="opt"><span>{p.name}</span><span class="optm">{p.phone ?? ''}{p.balance > 0 ? ` · due ${formatPaise(p.balance)}` : ''}</span></span>
				{/snippet}
				{#snippet footer(q: string)}
					<div class="acfoot">
						{#if kind.payable}
							<button type="button" onmousedown={(e) => e.preventDefault()} onclick={useCashSale}>{isSale ? 'Cash Sale (walk-in, paid now)' : 'Cash Purchase (paid now)'}</button>
						{/if}
						{#if app.can('parties.edit')}
							<button type="button" onmousedown={(e) => e.preventDefault()} onclick={() => { newPartyName = q; partyFormOpen = true; }}>+ Add “{q || 'new party'}”</button>
						{/if}
					</div>
				{/snippet}
			</Autocomplete>
			{#if party}
				<p class="pinfo">{party.gstin ?? 'Unregistered'}{party.balance > 0 ? ` · already owes ${formatPaise(party.balance)}` : ''}{party.creditLimit != null ? ` · limit ${formatPaise(party.creditLimit)}` : ''}</p>
			{:else if cashSale}
				<p class="pinfo">No saved party — must be paid in full.</p>
			{/if}
		</div>
		<TextField label="Date" type="date" bind:value={docDate} required />
		{#if kind.payable}
			<TextField label="Due date" type="date" bind:value={dueDate} />
		{:else if kind.refLabel}
			<TextField label={kind.refLabel} bind:value={refNumber} maxlength={40} />
		{:else}
			<span></span>
		{/if}
		{#if warehouses.length > 1}
			<SelectField label="Godown" bind:value={warehouseId} options={warehouses.map((w) => ({ value: w.id, label: w.name }))} />
		{/if}
		<SelectField
			label="Place of supply"
			bind:value={placeOfSupply}
			placeholder="Customer's state"
			options={states.map((s) => ({ value: s.code, label: `${s.code}-${s.name}` }))}
		/>
	</section>

	<section class="card lines">
		<table>
			<thead>
				<tr>
					<th class="n">#</th>
					<th class="item">Item</th>
					<th>HSN/SAC</th>
					<th class="q">Qty</th>
					<th>Unit</th>
					<th class="p">Price (₹)</th>
					<th class="d">Disc %</th>
					{#if chargesGst}<th class="g">GST</th>{/if}
					<th class="a r">Amount</th>
					<th></th>
				</tr>
			</thead>
			<tbody>
				{#each lines as line, i (line.key)}
					{@const res = preview?.lines[lines.slice(0, i).filter((l) => l.itemName.trim()).length]}
					<tr>
						<td class="n">{i + 1}</td>
						<td class="item">
							<Autocomplete
								label="Item {i + 1}"
								hideLabel
								placeholder="Search or type item"
								bind:text={line.itemName}
								search={(q) => listItems(q)}
								onpick={(it: ItemRow) => pickItem(line, it)}
							>
								{#snippet row(it: ItemRow)}
									<span class="opt"><span>{it.name}</span><span class="optm">{formatPaise(it.salePrice)}{it.trackStock ? ` · ${formatQty(it.stockQty)} ${it.unitCode} in stock` : ''}</span></span>
								{/snippet}
							</Autocomplete>
							{#if line.stock !== null && !incoming && (parseQty(line.qty) ?? 0) > line.stock}
								<span class="warn">Only {formatQty(line.stock)} in stock</span>
							{/if}
							{#if line.trackBatches && kind.posts}
								<div class="batch">
									{#if incoming}
										<input class="cell" bind:value={line.batchNo} placeholder="Batch no." aria-label="Batch line {i + 1}" />
										<input class="cell" type="date" bind:value={line.expiry} aria-label="Expiry line {i + 1}" title="Expiry date" />
									{:else}
										<select class="cell" bind:value={line.batchNo} aria-label="Batch line {i + 1}">
											<option value="">Choose batch</option>
											{#each line.batches as b (b.id)}<option value={b.batchNo}>{b.batchNo} · {formatQty(b.qty)}{b.expiryDate ? ` · exp ${b.expiryDate}` : ''}</option>{/each}
										</select>
									{/if}
								</div>
							{/if}
						</td>
						<td><input class="cell" bind:value={line.hsnSac} maxlength="8" inputmode="numeric" aria-label="HSN/SAC line {i + 1}" /></td>
						<td class="q"><input class="cell r" bind:value={line.qty} inputmode="decimal" aria-label="Quantity line {i + 1}" /></td>
						<td>
							<select class="cell" bind:value={line.unitCode} aria-label="Unit line {i + 1}">
								{#each units as u (u.code)}<option value={u.code}>{u.code}</option>{/each}
							</select>
						</td>
						<td class="p">
							<input class="cell r" bind:value={line.price} inputmode="decimal" aria-label="Price line {i + 1}" />
							{#if chargesGst}
								<label class="incl"><input type="checkbox" bind:checked={line.incl} /> incl. GST</label>
							{/if}
						</td>
						<td class="d"><input class="cell r" bind:value={line.discount} inputmode="decimal" placeholder="0" aria-label="Discount line {i + 1}" /></td>
						{#if chargesGst}
							<td class="g">
								<select class="cell" bind:value={line.gstRate} aria-label="GST rate line {i + 1}">
									{#each GST_RATES as r (r)}<option value={String(r)}>{formatRate(r)}</option>{/each}
								</select>
							</td>
						{/if}
						<td class="a r num">{res ? formatPaise(res.total) : '—'}</td>
						<td><button class="del" type="button" aria-label="Remove line {i + 1}" onclick={() => removeLine(line.key)}>×</button></td>
					</tr>
				{/each}
			</tbody>
		</table>
		<div class="addrow">
			<Button variant="ghost" size="sm" onclick={() => lines.push(blankLine())}><Icon name="plus" size={14} /> Add row</Button>
			<Button variant="ghost" size="sm" onclick={() => charges.push({ key: nextKey++, name: 'Freight', amount: '', gstRate: '1800' })}><Icon name="plus" size={14} /> Add charge (freight, packing…)</Button>
		</div>
		{#if charges.length}
			<table class="charges">
				<tbody>
					{#each charges as ch, ci (ch.key)}
						{@const res = preview?.lines[lines.filter((l) => l.itemName.trim()).length + charges.slice(0, ci).filter((c) => c.name.trim()).length]}
						<tr>
							<td class="n">+</td>
							<td><input class="cell" bind:value={ch.name} placeholder="Charge name" aria-label="Charge name" /></td>
							<td class="p"><input class="cell r" bind:value={ch.amount} inputmode="decimal" placeholder="Amount" aria-label="Charge amount" /></td>
							{#if chargesGst}
								<td class="g">
									<select class="cell" bind:value={ch.gstRate} aria-label="Charge GST">
										{#each GST_RATES as r (r)}<option value={String(r)}>{formatRate(r)}</option>{/each}
									</select>
								</td>
							{/if}
							<td class="a r num">{res ? formatPaise(res.total) : '—'}</td>
							<td><button class="del" type="button" aria-label="Remove charge" onclick={() => (charges = charges.filter((c) => c.key !== ch.key))}>×</button></td>
						</tr>
					{/each}
				</tbody>
			</table>
		{/if}
	</section>

	<div class="bottom">
		<section class="card">
			{#if kind.payable && kind.refLabel}
				<TextField label={kind.refLabel} bind:value={refNumber} maxlength={40} />
			{/if}
			<TextField label="Notes (printed)" bind:value={notes} maxlength={500} />
			{#if canReceive}
				<div class="recv">
					<h3>{isSale ? 'Payment received now' : 'Payment made now'}</h3>
					<div class="row">
						<TextField label="Amount (₹)" bind:value={received} inputmode="decimal" placeholder="0" />
						<SelectField label="Mode" bind:value={mode} options={PAYMENT_MODES} />
					</div>
					{#if rcvPaise > 0 && mode !== 'cash'}
						{#if banks.length === 0}
							<Alert tone="warning">Add a bank account in Cash & Bank, or choose Cash.</Alert>
						{:else}
							<div class="row">
								<SelectField label="Into account" bind:value={bankAccountId} options={banks.map((b) => ({ value: b.accountId, label: b.name }))} />
								<TextField label="Reference" bind:value={reference} maxlength={40} />
							</div>
						{/if}
					{/if}
					{#if grand > 0}<Button variant="ghost" size="sm" onclick={receiveFull}>Received in full ({formatPaise(grand)})</Button>{/if}
				</div>
			{/if}
		</section>

		<section class="card totals" aria-live="polite">
			{#if previewError}<Alert tone="warning">{previewError}</Alert>{/if}
			{#if preview}
				{@const t = preview.totals}
				<label class="billdisc">Discount on bill (%)
					<input class="cell r" bind:value={extraDiscount} inputmode="decimal" placeholder="0" />
				</label>
				<dl>
					<dt>Supply</dt>
					<dd>{preview.supplyType === 'inter' ? 'Inter-state (IGST)' : preview.supplyType === 'intra_ut' ? 'Within UT (CGST + UTGST)' : 'Within state (CGST + SGST)'} · {stateName(preview.placeOfSupply)}</dd>
					{#if t.discount > 0}<dt>Discount</dt><dd class="num">−{formatPaise(t.discount)}</dd>{/if}
					<dt>Taxable value</dt><dd class="num">{formatPaise(t.taxable)}</dd>
					{#if t.cgst > 0}<dt>CGST</dt><dd class="num">{formatPaise(t.cgst)}</dd>{/if}
					{#if t.sgst > 0}<dt>SGST</dt><dd class="num">{formatPaise(t.sgst)}</dd>{/if}
					{#if t.utgst > 0}<dt>UTGST</dt><dd class="num">{formatPaise(t.utgst)}</dd>{/if}
					{#if t.igst > 0}<dt>IGST</dt><dd class="num">{formatPaise(t.igst)}</dd>{/if}
					{#if t.cess > 0}<dt>Cess</dt><dd class="num">{formatPaise(t.cess)}</dd>{/if}
					<dt><label class="ro"><input type="checkbox" bind:checked={roundOff} /> Round off</label></dt>
					<dd class="num">{t.roundOff === 0 ? '—' : formatPaise(t.roundOff)}</dd>
				</dl>
				<div class="grand"><span>Total</span><strong class="num">{formatPaise(t.grandTotal)}</strong></div>
				{#if rcvPaise > 0}
					<div class="due"><span>Balance due</span><strong class="num">{formatPaise(Math.max(0, t.grandTotal - rcvPaise))}</strong></div>
				{/if}
			{:else if !previewError}
				<p class="muted">Add an item to see totals.</p>
			{/if}
		</section>
	</div>
</div>

<PartyForm
	open={partyFormOpen}
	defaultType={isSale ? 'customer' : 'supplier'}
	initialName={newPartyName}
	onclose={() => (partyFormOpen = false)}
	onsaved={(p) => { partyFormOpen = false; pickParty({ id: p.id, name: p.name, partyType: p.partyType, phone: p.phone, gstin: p.gstin, balance: p.balance }); }}
/>

<style>
	.inv {
		display: flex;
		flex-direction: column;
		gap: var(--space-4);
		max-width: 1280px;
	}
	.top {
		display: flex;
		justify-content: space-between;
		align-items: flex-end;
	}
	.sub {
		color: var(--color-text-muted);
	}
	.acts {
		display: flex;
		gap: var(--space-2);
	}
	kbd {
		font-family: var(--font-sans);
		font-size: var(--text-xs);
		opacity: 0.75;
		margin-left: 4px;
	}
	.card {
		background: var(--color-surface);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-lg);
		padding: var(--space-4);
	}
	.head {
		display: grid;
		grid-template-columns: 2fr 1fr 1fr repeat(auto-fit, minmax(150px, 1fr));
		gap: var(--space-3);
		align-items: start;
	}
	.pinfo {
		font-size: var(--text-xs);
		color: var(--color-text-muted);
		margin-top: 4px;
	}
	.opt {
		display: flex;
		justify-content: space-between;
		gap: var(--space-3);
	}
	.optm {
		color: var(--color-text-subtle);
		font-size: var(--text-xs);
	}
	.acfoot {
		display: grid;
	}
	.acfoot button {
		text-align: left;
		border: 0;
		background: none;
		padding: 6px 8px;
		border-radius: var(--radius-sm);
		color: var(--green-800);
		font-weight: var(--weight-medium);
		cursor: pointer;
	}
	.acfoot button:hover {
		background: var(--lime-100);
	}
	.lines {
		padding: 0;
		overflow: visible;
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
		background: var(--gray-25);
	}
	td {
		padding: 6px var(--space-2);
		border-bottom: 1px solid var(--gray-100);
		vertical-align: top;
	}
	.n {
		width: 32px;
		color: var(--color-text-subtle);
		padding-top: 14px;
	}
	.item {
		min-width: 240px;
	}
	.q {
		width: 80px;
	}
	.p {
		width: 130px;
	}
	.d {
		width: 70px;
	}
	.g {
		width: 90px;
	}
	.a {
		width: 120px;
		padding-top: 14px;
	}
	.r {
		text-align: right;
	}
	.cell {
		width: 100%;
		height: var(--control-height);
		padding: 0 var(--space-2);
		border: 1px solid var(--color-border-strong);
		border-radius: var(--radius-md);
		background: var(--color-surface);
	}
	.cell:focus {
		outline: none;
		border-color: var(--color-focus);
		box-shadow: 0 0 0 3px rgb(47 155 111 / 0.18);
	}
	.incl {
		display: flex;
		gap: 4px;
		align-items: center;
		font-size: var(--text-xs);
		color: var(--color-text-muted);
		margin-top: 2px;
	}
	.warn {
		font-size: var(--text-xs);
		color: var(--warning-600);
	}
	.del {
		border: 0;
		background: none;
		font-size: 18px;
		color: var(--color-text-subtle);
		cursor: pointer;
		padding: 6px;
		border-radius: var(--radius-sm);
	}
	.del:hover {
		background: var(--danger-50);
		color: var(--danger-600);
	}
	.addrow {
		padding: var(--space-2);
		display: flex;
		gap: var(--space-2);
	}
	.charges {
		border-top: 1px solid var(--color-border);
	}
	.batch {
		display: flex;
		gap: 4px;
		margin-top: 4px;
	}
	.billdisc {
		display: flex;
		justify-content: space-between;
		align-items: center;
		gap: var(--space-3);
		font-size: var(--text-sm);
		color: var(--color-text-muted);
	}
	.billdisc input {
		width: 90px;
	}
	.bottom {
		display: grid;
		grid-template-columns: 1fr 380px;
		gap: var(--space-4);
		align-items: start;
	}
	.bottom > .card:first-child {
		display: grid;
		gap: var(--space-4);
	}
	.recv {
		display: grid;
		gap: var(--space-3);
	}
	.row {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: var(--space-3);
	}
	.totals {
		display: grid;
		gap: var(--space-3);
	}
	dl {
		display: grid;
		grid-template-columns: 1fr auto;
		gap: var(--space-2) var(--space-4);
		margin: 0;
	}
	dt {
		color: var(--color-text-muted);
	}
	dd {
		margin: 0;
		text-align: right;
	}
	.ro {
		display: flex;
		gap: 6px;
		align-items: center;
	}
	.grand {
		display: flex;
		justify-content: space-between;
		align-items: baseline;
		padding-top: var(--space-3);
		border-top: 1px solid var(--color-border);
	}
	.grand strong {
		font-size: var(--text-xl);
		color: var(--green-900);
	}
	.due {
		display: flex;
		justify-content: space-between;
		color: var(--warning-600);
	}
	.muted {
		color: var(--color-text-muted);
	}
</style>
