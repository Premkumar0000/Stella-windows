<script lang="ts">
	import { printPage } from '#lib/services/extras.ts';
	import { onMount } from 'svelte';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import Button from '#lib/components/Button.svelte';
	import Badge from '#lib/components/Badge.svelte';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import Modal from '#lib/components/Modal.svelte';
	import TextField from '#lib/components/TextField.svelte';
	import Segmented from '#lib/components/Segmented.svelte';
	import { errorMessage } from '#lib/services/ipc.ts';
	import { formatIsoDate, formatPaise, formatQty, formatRate, todayIso } from '#lib/format/money.ts';
	import { parseQty } from '#lib/format/input.ts';
	import { app } from '#lib/stores/session.svelte.ts';
	import type { Batch, Item, ItemRow, StockMove, Warehouse, WarehouseStock } from '#lib/types/api.ts';
	import SelectField from '#lib/components/SelectField.svelte';
	import { code128Svg } from '#lib/format/barcode.ts';
	import { createWarehouse, importCsv, itemBatches, itemWarehouseStock, listWarehouses, saveImportTemplate, transferStock } from '#lib/modules/stock/api.ts';
	import ItemForm from './ItemForm.svelte';
	import Pager from '#lib/components/Pager.svelte';
	import { adjustStock, getItem, itemMovements, listItems } from './api.ts';

	let search = $state('');
	let filter = $state<'all' | 'low'>('all');
	let rows = $state<ItemRow[]>([]);
	let selected = $state<Item | null>(null);
	let moves = $state<StockMove[]>([]);
	let error = $state<string | null>(null);
	let loaded = $state(false);
	let formOpen = $state(false);
	let editing = $state<Item | null>(null);
	let adjOpen = $state(false);
	let adjQty = $state('');
	let adjDir = $state<'add' | 'remove'>('add');
	let adjNote = $state('');
	let adjError = $state<string | null>(null);
	let adjBusy = $state(false);
	let timer: ReturnType<typeof setTimeout> | undefined;
	const PAGE = 50;
	let page = $state(0);
	let hasMore = $state(false);


	const seeCost = $derived(app.can('items.view_cost'));
	let whStock = $state<WarehouseStock[]>([]);
	let batches = $state<Batch[]>([]);
	let warehouses = $state<Warehouse[]>([]);
	let notice = $state<string | null>(null);
	let godownsOpen = $state(false);
	let newGodown = $state('');
	let trOpen = $state(false);
	let tr = $state({ from: '', to: '', qty: '', batch: '' });
	let trError = $state<string | null>(null);
	let labelOpen = $state(false);
	let labelCount = $state('12');
	let labelSvg = $derived(selected ? code128Svg(selected.barcode || selected.code || '') : null);
	let importErrors = $state<string[]>([]);

	async function loadWarehouses() {
		warehouses = await listWarehouses().catch(() => []);
	}
	async function doImport() {
		try {
			const r = await importCsv('items');
			if (!r) return;
			notice = `Imported ${r.created} item(s).${r.errors.length ? ` ${r.errors.length} row(s) skipped.` : ''}`;
			importErrors = r.errors;
			await load();
		} catch (e) {
			error = errorMessage(e);
		}
	}

	async function load() {
		try {
			const r = await listItems(search, filter === 'low', page * PAGE, PAGE + 1);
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
			[selected, moves, whStock] = await Promise.all([getItem(id), itemMovements(id), itemWarehouseStock(id)]);
			batches = selected.trackBatches ? await itemBatches(id) : [];
		} catch (e) {
			error = errorMessage(e);
		}
	}

	onMount(() => {
		if (new URLSearchParams(location.search).get('filter') === 'low') filter = 'low';
		void load();
		void loadWarehouses();
	});

	function onsearch() {
		clearTimeout(timer);
		timer = setTimeout(() => {
			page = 0;
			void load();
		}, 150);
	}

	async function saved(i: Item) {
		formOpen = false;
		await load();
		await open(i.id);
	}

	async function doAdjust(e: SubmitEvent) {
		e.preventDefault();
		if (!selected) return;
		const q = parseQty(adjQty);
		if (!q) {
			adjError = 'Enter a quantity';
			return;
		}
		adjBusy = true;
		adjError = null;
		try {
			await adjustStock(selected.id, adjDir === 'add' ? q : -q, todayIso(), adjNote);
			adjOpen = false;
			await load();
			await open(selected.id);
		} catch (err) {
			adjError = errorMessage(err);
		} finally {
			adjBusy = false;
		}
	}

	const sourceLabel: Record<string, string> = {
		opening: 'Opening stock',
		sale_invoice: 'Sale',
		sale_invoice_cancel: 'Sale cancelled',
		sale_return: 'Sale return',
		sale_return_cancel: 'Return cancelled',
		purchase_bill: 'Purchase',
		purchase_bill_cancel: 'Purchase cancelled',
		purchase_return: 'Purchase return',
		purchase_return_cancel: 'Return cancelled',
		sale: 'Sale',
		sale_cancel: 'Sale cancelled',
		adjustment: 'Adjustment',
		transfer: 'Godown transfer'
	};
</script>

<PageHeader title="Items" subtitle="Products, services and stock">
	{#snippet actions()}
		<Button variant="secondary" onclick={() => { newGodown = ''; godownsOpen = true; void loadWarehouses(); }}>Godowns</Button>
		{#if app.can('items.edit')}
			<Button variant="secondary" onclick={doImport}>Import CSV</Button>
			<Button onclick={() => { editing = null; formOpen = true; }}><Icon name="plus" size={16} /> Add item</Button>
		{/if}
	{/snippet}
</PageHeader>

{#if error}<Alert tone="danger">{error}</Alert>{/if}
{#if notice}
	<Alert tone={importErrors.length ? 'warning' : 'success'} title={notice}>
		{#if importErrors.length}<ul class="errs">{#each importErrors.slice(0, 8) as e (e)}<li>{e}</li>{/each}</ul>{/if}
		<button class="lnk" onclick={() => saveImportTemplate('items')}>Download the CSV template</button>
	</Alert>
{/if}

<div class="split">
	<section class="list">
		<div class="tools">
			<SearchInput bind:value={search} placeholder="Search name, code or scan barcode" oninput={onsearch} />
			<Segmented label="Filter" bind:value={filter} onchange={() => { page = 0; void load(); }} options={[{ value: 'all', label: 'All' }, { value: 'low', label: 'Low stock' }]} />
		</div>
		{#if loaded && rows.length === 0}
			<EmptyState icon="items" title={search || filter === 'low' ? 'No matching items' : 'No items yet'} text={search || filter === 'low' ? undefined : 'Add the products and services you sell.'} />
		{:else}
			<table>
				<thead>
					<tr><th>Item</th><th class="r">Sale price</th>{#if seeCost}<th class="r">Purchase</th>{/if}<th class="r">Stock</th></tr>
				</thead>
				<tbody>
					{#each rows as r (r.id)}
						<tr class:active={selected?.id === r.id} onclick={() => open(r.id)}>
							<td>
								<span class="name">{r.name}</span>
								<span class="meta">{r.code ?? ''} {r.itemType === 'service' ? 'Service' : ''}</span>
							</td>
							<td class="r num">{formatPaise(r.salePrice)}</td>
							{#if seeCost}<td class="r num">{formatPaise(r.purchasePrice ?? 0)}</td>{/if}
							<td class="r num">
								{#if r.trackStock}
									<span class:low={r.isLow}>{formatQty(r.stockQty)} {r.unitCode}</span>
									{#if r.isLow}<Badge tone="warning">Low</Badge>{/if}
								{:else}—{/if}
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
			<Pager {page} pageSize={PAGE} shown={rows.length} {hasMore} onchange={(p) => { page = p; void load(); }} />
		{/if}
	</section>

	<section class="detail">
		{#if !selected}
			<EmptyState icon="items" title="Select an item" text="See its stock and every movement." />
		{:else}
			<header class="dh">
				<div>
					<h2>{selected.name}</h2>
					<p class="sub">
						{selected.hsnSac ? `HSN/SAC ${selected.hsnSac}` : 'No HSN/SAC'} · GST {formatRate(selected.gstRate)} · {selected.unitCode}
					</p>
				</div>
				<div class="acts">
					{#if selected.trackStock && app.can('inventory.adjust')}
						<Button variant="secondary" onclick={() => { adjQty = ''; adjNote = ''; adjError = null; adjOpen = true; }}>Adjust stock</Button>
						{#if warehouses.length > 1}
							<Button variant="secondary" onclick={() => { tr = { from: whStock[0]?.warehouseId ?? '', to: whStock[1]?.warehouseId ?? '', qty: '', batch: '' }; trError = null; trOpen = true; }}>Transfer</Button>
						{/if}
					{/if}
					{#if labelSvg}<Button variant="secondary" onclick={() => (labelOpen = true)}>Labels</Button>{/if}
					{#if app.can('items.edit')}
						<Button variant="secondary" onclick={() => { editing = selected; formOpen = true; }}>Edit</Button>
					{/if}
				</div>
			</header>
			<div class="kpis">
				<div><span>Sale price</span><strong class="num">{formatPaise(selected.salePrice)}</strong><small>{selected.salePriceIncludesTax ? 'incl. GST' : 'excl. GST'}</small></div>
				{#if seeCost && selected.purchasePrice !== undefined}
					<div><span>Purchase price</span><strong class="num">{formatPaise(selected.purchasePrice)}</strong></div>
				{/if}
				{#if selected.trackStock}
					<div><span>In stock</span><strong class="num">{formatQty(selected.stockQty)} {selected.unitCode}</strong>{#if selected.lowStockQty != null}<small>Alert at {formatQty(selected.lowStockQty)}</small>{/if}</div>
				{/if}
			</div>
			{#if selected.trackStock && whStock.length > 1}
				<h3>By godown</h3>
				<table class="moves mini">
					<tbody>
						{#each whStock as w (w.warehouseId)}<tr><td>{w.warehouseName}</td><td class="r num">{formatQty(w.qty)} {selected.unitCode}</td></tr>{/each}
					</tbody>
				</table>
			{/if}
			{#if batches.length > 0}
				<h3>Batches</h3>
				<table class="moves mini">
					<thead><tr><th>Batch</th><th>Expiry</th><th class="r">Qty</th></tr></thead>
					<tbody>
						{#each batches as b (b.id)}
							<tr><td>{b.batchNo}</td><td>{b.expiryDate ? formatIsoDate(b.expiryDate) : '—'}</td><td class="r num">{formatQty(b.qty)}</td></tr>
						{/each}
					</tbody>
				</table>
			{/if}
			{#if selected.trackStock}
				<h3>Stock movements</h3>
				{#if moves.length === 0}
					<p class="muted">No stock movements yet.</p>
				{:else}
					<table class="moves">
						<thead><tr><th>Date</th><th>Type</th><th>Note</th><th class="r">Qty</th></tr></thead>
						<tbody>
							{#each moves as m (m.id)}
								<tr>
									<td>{formatIsoDate(m.date)}</td>
									<td>{sourceLabel[m.sourceType] ?? m.sourceType}</td>
									<td>
										{#if m.sourceId && !['opening', 'adjustment'].includes(m.sourceType)}<a href="/documents/{m.sourceId}">View document</a>{:else}{m.note ?? ''}{/if}
									</td>
									<td class="r num" class:pos={m.qty > 0} class:neg={m.qty < 0}>{m.qty > 0 ? '+' : ''}{formatQty(m.qty)}</td>
								</tr>
							{/each}
						</tbody>
					</table>
				{/if}
			{/if}
		{/if}
	</section>
</div>

<ItemForm open={formOpen} item={editing} onclose={() => (formOpen = false)} onsaved={saved} />

<Modal open={adjOpen} title="Adjust stock" width={440} onclose={() => (adjOpen = false)}>
	<form id="adj-form" class="adj" onsubmit={doAdjust} novalidate>
		{#if adjError}<Alert tone="danger">{adjError}</Alert>{/if}
		<Segmented label="Direction" bind:value={adjDir} options={[{ value: 'add', label: 'Add stock' }, { value: 'remove', label: 'Remove stock' }]} />
		<TextField label="Quantity ({selected?.unitCode})" bind:value={adjQty} inputmode="decimal" required />
		<TextField label="Reason" bind:value={adjNote} required maxlength={200} hint="e.g. Damaged, count correction" />
	</form>
	{#snippet footer()}
		<Button variant="secondary" onclick={() => (adjOpen = false)}>Cancel</Button>
		<Button type="submit" form="adj-form" loading={adjBusy} disabled={!adjQty || !adjNote.trim()}>Save</Button>
	{/snippet}
</Modal>

<Modal open={godownsOpen} title="Godowns" width={520} onclose={() => (godownsOpen = false)}>
	<div class="adj">
		<table class="moves">
			<thead><tr><th>Godown</th><th class="r">Items</th>{#if seeCost}<th class="r">Value</th>{/if}</tr></thead>
			<tbody>
				{#each warehouses as w (w.id)}
					<tr><td>{w.name} {#if w.isDefault}<Badge>Default</Badge>{/if}</td><td class="r">{w.itemCount}</td>{#if seeCost}<td class="r num">{formatPaise(w.stockValue)}</td>{/if}</tr>
				{/each}
			</tbody>
		</table>
		{#if app.can('items.edit')}
			<div class="addg">
				<TextField label="New godown" bind:value={newGodown} maxlength={60} placeholder="e.g. Back store" />
				<Button variant="secondary" disabled={!newGodown.trim()} onclick={async () => { try { await createWarehouse(newGodown, null); newGodown = ''; await loadWarehouses(); } catch (e) { error = errorMessage(e); } }}>Add</Button>
			</div>
		{/if}
	</div>
</Modal>

<Modal open={trOpen} title="Move stock between godowns" width={460} onclose={() => (trOpen = false)}>
	<form id="tr-form" class="adj" onsubmit={async (e) => { e.preventDefault(); if (!selected) return; const q = parseQty(tr.qty); if (!q) { trError = 'Enter a quantity'; return; } try { await transferStock(selected.id, q, tr.from, tr.to, todayIso(), tr.batch || null); trOpen = false; await open(selected.id); } catch (err) { trError = errorMessage(err); } }} novalidate>
		{#if trError}<Alert tone="danger">{trError}</Alert>{/if}
		<SelectField label="From" bind:value={tr.from} options={whStock.map((w) => ({ value: w.warehouseId, label: `${w.warehouseName} (${formatQty(w.qty)})` }))} />
		<SelectField label="To" bind:value={tr.to} options={whStock.map((w) => ({ value: w.warehouseId, label: w.warehouseName }))} />
		{#if batches.length}<SelectField label="Batch" bind:value={tr.batch} options={[{ value: '', label: 'No batch' }, ...batches.map((b) => ({ value: b.id, label: b.batchNo }))]} />{/if}
		<TextField label="Quantity ({selected?.unitCode})" bind:value={tr.qty} inputmode="decimal" />
	</form>
	{#snippet footer()}
		<Button variant="secondary" onclick={() => (trOpen = false)}>Cancel</Button>
		<Button type="submit" form="tr-form">Move stock</Button>
	{/snippet}
</Modal>

<Modal open={labelOpen} title="Print barcode labels" width={640} onclose={() => (labelOpen = false)}>
	<div class="adj">
		<TextField label="Number of labels" bind:value={labelCount} inputmode="numeric" />
		<div class="labels print-area">
			{#each Array.from({ length: Math.min(200, Math.max(1, Number(labelCount) || 1)) }) as _, i (i)}
				<div class="label">
					<strong>{selected?.name}</strong>
					<!-- SVG built locally from the item's barcode/code text (bars only). -->
					<span class="bars">{@html labelSvg}</span>
					<span class="code">{selected?.barcode || selected?.code}</span>
					<span class="price">{selected ? formatPaise(selected.salePrice) : ''}{selected?.mrp ? ` · MRP ${formatPaise(selected.mrp)}` : ''}</span>
				</div>
			{/each}
		</div>
	</div>
	{#snippet footer()}
		<Button variant="secondary" onclick={() => (labelOpen = false)}>Close</Button>
		<Button onclick={() => printPage().catch((e) => (error = errorMessage(e)))}>Print labels</Button>
	{/snippet}
</Modal>

<style>
	.errs {
		margin: 4px 0;
		padding-left: 18px;
		font-size: var(--text-xs);
	}
	.lnk {
		border: 0;
		background: none;
		color: var(--green-800);
		cursor: pointer;
		padding: 0;
		font-size: var(--text-sm);
	}
	.mini {
		margin-bottom: var(--space-4);
	}
	.addg {
		display: grid;
		grid-template-columns: 1fr auto;
		gap: var(--space-2);
		align-items: end;
	}
	.labels {
		display: grid;
		grid-template-columns: repeat(3, 1fr);
		gap: 6px;
		max-height: 340px;
		overflow: auto;
	}
	.label {
		border: 1px dashed var(--gray-300);
		padding: 6px;
		display: grid;
		justify-items: center;
		font-size: 10px;
		text-align: center;
		gap: 2px;
	}
	.label .bars :global(svg) {
		width: 150px;
		height: 36px;
	}
	.label .code {
		font-family: var(--font-mono);
		letter-spacing: 1px;
	}
	@media print {
		:global(body *) {
			visibility: hidden;
		}
		.print-area,
		.print-area :global(*) {
			visibility: visible;
		}
		.print-area {
			position: fixed;
			inset: 0;
			max-height: none;
			overflow: visible;
		}
	}
	.split {
		display: grid;
		grid-template-columns: minmax(420px, 1.2fr) 1fr;
		gap: var(--space-4);
		align-items: start;
	}
	section {
		background: var(--color-surface);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-lg);
	}
	.list {
		max-height: calc(100vh - 190px);
		overflow: auto;
	}
	.tools {
		display: flex;
		gap: var(--space-2);
		padding: var(--space-3);
		border-bottom: 1px solid var(--color-border);
		position: sticky;
		top: 0;
		background: var(--color-surface);
		z-index: 1;
	}
	.tools :global(.search) {
		flex: 1;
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
	tbody tr {
		cursor: pointer;
	}
	.list tbody tr:hover {
		background: var(--gray-50);
	}
	tr.active {
		background: var(--lime-100);
	}
	.moves tbody tr {
		cursor: default;
	}
	.name {
		display: block;
		font-weight: var(--weight-medium);
	}
	.meta {
		font-size: var(--text-xs);
		color: var(--color-text-subtle);
	}
	.r {
		text-align: right;
	}
	.low {
		color: var(--warning-600);
		font-weight: var(--weight-semibold);
		margin-right: 4px;
	}
	.pos {
		color: var(--success-600);
	}
	.neg {
		color: var(--danger-600);
	}
	.detail {
		padding: var(--space-5);
	}
	.dh {
		display: flex;
		justify-content: space-between;
		gap: var(--space-4);
	}
	.sub {
		color: var(--color-text-muted);
		font-size: var(--text-sm);
	}
	.acts {
		display: flex;
		gap: var(--space-2);
	}
	.kpis {
		display: grid;
		grid-template-columns: repeat(3, 1fr);
		gap: var(--space-3);
		margin: var(--space-4) 0 var(--space-5);
	}
	.kpis div {
		background: var(--gray-50);
		border-radius: var(--radius-md);
		padding: var(--space-3);
		display: grid;
	}
	.kpis span,
	.kpis small {
		font-size: var(--text-xs);
		color: var(--color-text-muted);
	}
	.kpis strong {
		font-size: var(--text-md);
	}
	h3 {
		margin-bottom: var(--space-2);
	}
	.muted {
		color: var(--color-text-muted);
	}
	.adj {
		display: grid;
		gap: var(--space-4);
	}
</style>
