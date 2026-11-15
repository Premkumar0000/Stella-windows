<script lang="ts">
	import { onMount } from 'svelte';
	import Modal from '#lib/components/Modal.svelte';
	import TextField from '#lib/components/TextField.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	import Button from '#lib/components/Button.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import Segmented from '#lib/components/Segmented.svelte';
	import { errorMessage } from '#lib/services/ipc.ts';
	import { parsePercent, parseQty, parseRupees, percentText, qtyText, rupeesText } from '#lib/format/input.ts';
	import { formatRate, todayIso } from '#lib/format/money.ts';
	import { GST_RATES } from '#lib/format/labels.ts';
	import { getUnits } from '#lib/stores/reference.ts';
	import { app } from '#lib/stores/session.svelte.ts';
	import type { Item, ItemType, Unit } from '#lib/types/api.ts';
	import { createItem, updateItem } from './api.ts';

	interface Props {
		open: boolean;
		item?: Item | null;
		onclose: () => void;
		onsaved: (i: Item) => void;
	}
	let { open, item = null, onclose, onsaved }: Props = $props();

	let units = $state<Unit[]>([]);
	let name = $state('');
	let itemType = $state<ItemType>('goods');
	let code = $state('');
	let barcode = $state('');
	let hsnSac = $state('');
	let unitCode = $state('PCS');
	let category = $state('');
	let salePrice = $state('');
	let saleIncl = $state('excl');
	let purchasePrice = $state('');
	let purchaseIncl = $state('excl');
	let mrp = $state('');
	let gstRate = $state('1800');
	let cess = $state('');
	let trackStock = $state(true);
	let trackBatches = $state(false);
	let lowStock = $state('');
	let openingQty = $state('');
	let openingRate = $state('');
	let busy = $state(false);
	let error = $state<string | null>(null);

	const editing = $derived(item !== null);
	const seeCost = $derived(app.can('items.view_cost'));
	const chargesGst = $derived(app.session?.business?.gstRegistration === 'regular');

	onMount(async () => {
		units = await getUnits().catch(() => []);
	});

	$effect(() => {
		if (!open) return;
		error = null;
		name = item?.name ?? '';
		itemType = item?.itemType ?? 'goods';
		code = item?.code ?? '';
		barcode = item?.barcode ?? '';
		hsnSac = item?.hsnSac ?? '';
		unitCode = item?.unitCode ?? 'PCS';
		category = item?.category ?? '';
		salePrice = item ? rupeesText(item.salePrice) : '';
		saleIncl = item?.salePriceIncludesTax ? 'incl' : 'excl';
		purchasePrice = item?.purchasePrice != null ? rupeesText(item.purchasePrice) : '';
		purchaseIncl = item?.purchasePriceIncludesTax ? 'incl' : 'excl';
		mrp = item?.mrp != null ? rupeesText(item.mrp) : '';
		gstRate = String(item?.gstRate ?? 1800);
		cess = item?.cessRate ? percentText(item.cessRate) : '';
		trackStock = item?.trackStock ?? true;
		trackBatches = item?.trackBatches ?? false;
		lowStock = item?.lowStockQty != null ? qtyText(item.lowStockQty) : '';
		openingQty = '';
		openingRate = '';
	});

	async function save(e: SubmitEvent) {
		e.preventDefault();
		error = null;
		const sp = parseRupees(salePrice);
		const pp = parseRupees(purchasePrice);
		const m = mrp.trim() ? parseRupees(mrp) : null;
		const c = parsePercent(cess);
		const low = lowStock.trim() ? parseQty(lowStock) : null;
		const oq = parseQty(openingQty);
		const orate = openingRate.trim() ? parseRupees(openingRate) : pp;
		if (sp === null || pp === null || (mrp.trim() && m === null) || c === null || (lowStock.trim() && low === null) || oq === null || orate === null) {
			error = 'Check the numbers — prices like 120 or 120.50, quantities like 2 or 1.5';
			return;
		}
		busy = true;
		try {
			const input = {
				name,
				itemType,
				code: code.trim() || null,
				barcode: barcode.trim() || null,
				hsnSac: hsnSac.trim() || null,
				unitCode,
				category: category.trim() || null,
				salePrice: sp,
				salePriceIncludesTax: saleIncl === 'incl',
				purchasePrice: pp,
				purchasePriceIncludesTax: purchaseIncl === 'incl',
				mrp: m,
				gstRate: chargesGst ? Number(gstRate) : 0,
				cessRate: chargesGst ? c : 0,
				trackStock: itemType === 'goods' && trackStock,
				trackBatches: itemType === 'goods' && trackStock && trackBatches,
				lowStockQty: low,
				description: null,
				openingQty: oq,
				openingRate: orate,
				openingDate: todayIso()
			};
			onsaved(item ? await updateItem(item.id, input) : await createItem(input));
		} catch (err) {
			error = errorMessage(err);
		} finally {
			busy = false;
		}
	}
</script>

<Modal {open} title={editing ? 'Edit item' : 'Add item'} {onclose} width={680}>
	<form id="item-form" onsubmit={save} novalidate>
		{#if error}<Alert tone="danger">{error}</Alert>{/if}
		<div class="row">
			<TextField label="Item name" bind:value={name} required maxlength={120} />
			<div class="field">
				<span class="lbl">Type</span>
				<Segmented label="Item type" bind:value={itemType} options={[{ value: 'goods', label: 'Product' }, { value: 'service', label: 'Service' }]} />
			</div>
		</div>
		<div class="row3">
			<TextField label={itemType === 'goods' ? 'HSN code' : 'SAC code'} bind:value={hsnSac} inputmode="numeric" maxlength={8} />
			<SelectField label="Unit" bind:value={unitCode} options={units.map((u) => ({ value: u.code, label: `${u.name} (${u.code})` }))} />
			<TextField label="Category" bind:value={category} maxlength={60} />
		</div>
		<div class="row3">
			<TextField label="Item code / SKU" bind:value={code} maxlength={40} />
			<TextField label="Barcode" bind:value={barcode} maxlength={64} hint="Scan into this field" />
			<TextField label="MRP (₹)" bind:value={mrp} inputmode="decimal" />
		</div>
		<fieldset>
			<legend>Pricing{chargesGst ? ' & tax' : ''}</legend>
			<div class="row3">
				<TextField label="Sale price (₹)" bind:value={salePrice} inputmode="decimal" />
				{#if chargesGst}
					<SelectField label="Sale price is" bind:value={saleIncl} options={[{ value: 'excl', label: 'Without GST' }, { value: 'incl', label: 'Including GST' }]} />
					<SelectField label="GST rate" bind:value={gstRate} options={GST_RATES.map((r) => ({ value: String(r), label: formatRate(r) }))} />
				{/if}
			</div>
			{#if seeCost}
				<div class="row3">
					<TextField label="Purchase price (₹)" bind:value={purchasePrice} inputmode="decimal" />
					{#if chargesGst}
						<SelectField label="Purchase price is" bind:value={purchaseIncl} options={[{ value: 'excl', label: 'Without GST' }, { value: 'incl', label: 'Including GST' }]} />
						<TextField label="Cess (%)" bind:value={cess} inputmode="decimal" />
					{/if}
				</div>
			{/if}
		</fieldset>
		{#if itemType === 'goods'}
			<fieldset>
				<legend>Stock</legend>
				<label class="check"><input type="checkbox" bind:checked={trackStock} /> Track stock for this item</label>
				{#if trackStock}
					<label class="check"><input type="checkbox" bind:checked={trackBatches} /> Track batches and expiry dates (medicines, food, cosmetics)</label>
				{/if}
				{#if trackStock}
					<div class="row3">
						{#if !editing}
							<TextField label="Opening stock" bind:value={openingQty} inputmode="decimal" hint="Quantity you have now" />
							{#if seeCost}<TextField label="At price per unit (₹)" bind:value={openingRate} inputmode="decimal" hint="Defaults to purchase price" />{/if}
						{/if}
						<TextField label="Low stock alert at" bind:value={lowStock} inputmode="decimal" />
					</div>
				{/if}
			</fieldset>
		{/if}
	</form>
	{#snippet footer()}
		<Button variant="secondary" onclick={onclose}>Cancel</Button>
		<Button type="submit" form="item-form" loading={busy} disabled={!name.trim()}>Save item</Button>
	{/snippet}
</Modal>

<style>
	form {
		display: grid;
		gap: var(--space-4);
	}
	.row {
		display: grid;
		grid-template-columns: 2fr 1fr;
		gap: var(--space-3);
		align-items: start;
	}
	.row3 {
		display: grid;
		grid-template-columns: repeat(3, 1fr);
		gap: var(--space-3);
		align-items: start;
	}
	.field {
		display: grid;
		gap: var(--space-1);
	}
	.lbl {
		font-size: var(--text-sm);
		font-weight: var(--weight-medium);
		color: var(--gray-700);
	}
	fieldset {
		border: 1px solid var(--color-border);
		border-radius: var(--radius-md);
		padding: var(--space-3) var(--space-4) var(--space-4);
		display: grid;
		gap: var(--space-3);
		margin: 0;
	}
	legend {
		font-weight: var(--weight-semibold);
		padding: 0 var(--space-1);
	}
	.check {
		display: flex;
		gap: var(--space-2);
		align-items: center;
	}
</style>
