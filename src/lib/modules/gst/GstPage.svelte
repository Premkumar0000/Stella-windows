<script lang="ts">
	import PageHeader from '#lib/components/PageHeader.svelte';
	import Button from '#lib/components/Button.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import DateRange from '#lib/components/DateRange.svelte';
	import ReportTable from '#lib/components/ReportTable.svelte';
	import { errorMessage } from '#lib/services/ipc.ts';
	import { app } from '#lib/stores/session.svelte.ts';
	import type { Gstr1, Report } from '#lib/types/api.ts';
	import { exportGstr1, exportReport, gstr1Report, runReport } from '#lib/modules/reports/api.ts';
	import { exportGstr1Json, printPage, savePdf } from '#lib/services/extras.ts';
	import { canSavePdf } from '#lib/services/platform.ts';

	let tab = $state<'gstr1' | 'gstr3b'>('gstr1');
	let from = $state('');
	let to = $state('');
	let g1 = $state<Gstr1 | null>(null);
	let g3 = $state<Report | null>(null);
	let section = $state<keyof Gstr1>('b2b');
	let error = $state<string | null>(null);
	let saved = $state<string | null>(null);
	const registered = $derived(app.session?.business?.gstRegistration === 'regular');

	async function load() {
		if (!from || !to) return;
		error = null;
		saved = null;
		try {
			if (tab === 'gstr1') g1 = await gstr1Report(from, to);
			else g3 = await runReport({ name: 'gstr3b', from, to, partyId: null });
		} catch (e) {
			error = errorMessage(e);
		}
	}
	$effect(() => {
		void tab;
		if (from && to) void load();
	});

	async function doExport() {
		try {
			saved = tab === 'gstr1' ? await exportGstr1(from, to) : await exportReport({ name: 'gstr3b', from, to, partyId: null });
		} catch (e) {
			error = errorMessage(e);
		}
	}

	const sections: { key: keyof Gstr1; label: string }[] = [
		{ key: 'b2b', label: 'B2B' },
		{ key: 'b2cl', label: 'B2C large' },
		{ key: 'b2cs', label: 'B2C small' },
		{ key: 'cdnr', label: 'Credit notes' },
		{ key: 'hsn', label: 'HSN summary' },
		{ key: 'docs', label: 'Documents' }
	];
</script>

<PageHeader title="GST" subtitle="Prepare GSTR-1 and GSTR-3B figures from your invoices, bills and expenses" />

{#if !registered}
	<Alert tone="info" title="Your business is not on regular GST">
		GSTR-1 and GSTR-3B apply to regular taxpayers. Composition dealers file CMP-08 and GSTR-4; the sale and purchase reports
		have the figures you need.
	</Alert>
{/if}

<div class="bar">
	<nav class="tabs">
		<button class:on={tab === 'gstr1'} onclick={() => (tab = 'gstr1')}>GSTR-1</button>
		<button class:on={tab === 'gstr3b'} onclick={() => (tab = 'gstr3b')}>GSTR-3B</button>
	</nav>
	<DateRange bind:from bind:to onchange={load} />
	<div class="acts">
		<Button variant="secondary" onclick={() => printPage('A4L').catch((e) => (error = errorMessage(e)))}>Print</Button>
		{#if canSavePdf}<Button variant="secondary" onclick={async () => { try { saved = await savePdf(tab === 'gstr1' ? `GSTR-1 ${from} to ${to}` : `GSTR-3B ${from} to ${to}`, 'A4L'); } catch (e) { error = errorMessage(e); } }}>Save PDF</Button>{/if}
		<Button variant="secondary" onclick={doExport}>Export CSV</Button>
		{#if tab === 'gstr1' && registered}
			<Button onclick={async () => { try { saved = await exportGstr1Json(from, to); } catch (e) { error = errorMessage(e); } }}>Export GSTR-1 JSON</Button>
		{/if}
	</div>
</div>

{#if error}<Alert tone="danger">{error}</Alert>{/if}
{#if saved}<Alert tone="success">Saved {saved}</Alert>{/if}

{#if tab === 'gstr1' && g1}
	<div class="sections">
		{#each sections as s (s.key)}
			<button class:on={section === s.key} onclick={() => (section = s.key)}>
				{s.label} <span class="count">{g1[s.key].rows.length}</span>
			</button>
		{/each}
	</div>
	<div class="paper">
		<h2>{g1[section].title}</h2>
		<p class="sub">{app.session?.business?.gstin} · {g1[section].subtitle}</p>
		<ReportTable report={g1[section]} compact />
	</div>
{:else if tab === 'gstr3b' && g3}
	<div class="paper">
		<h2>{g3.title}</h2>
		<p class="sub">{app.session?.business?.gstin} · {g3.subtitle}</p>
		<ReportTable report={g3} />
	</div>
{/if}

<Alert tone="info" title="Filing happens on the GST portal">
	Stella prepares the figures and the GSTR-1 JSON (one month at a time); it does not file returns. Open the JSON in the GST
	offline tool to validate it before uploading on gst.gov.in, and check
	your input tax credit against GSTR-2B before filing. Direct e-invoice and e-way bill connections need a GST Suvidha Provider
	account and are not connected yet.
</Alert>

<style>
	.bar {
		display: flex;
		align-items: flex-end;
		gap: var(--space-4);
		margin: var(--space-4) 0;
		flex-wrap: wrap;
	}
	.tabs {
		display: inline-flex;
		background: var(--gray-100);
		border-radius: var(--radius-md);
		padding: 3px;
		align-self: flex-end;
	}
	.tabs button,
	.sections button {
		border: 0;
		background: none;
		padding: 6px 14px;
		border-radius: var(--radius-sm);
		cursor: pointer;
		font-weight: var(--weight-medium);
		color: var(--color-text-muted);
	}
	.tabs button.on {
		background: var(--color-surface);
		color: var(--green-900);
		box-shadow: var(--shadow-sm);
	}
	.acts {
		margin-left: auto;
		display: flex;
		gap: var(--space-2);
	}
	.sections {
		display: flex;
		gap: var(--space-1);
		margin-bottom: var(--space-3);
		flex-wrap: wrap;
	}
	.sections button.on {
		background: var(--lime-200);
		color: var(--green-900);
	}
	.count {
		font-size: var(--text-xs);
		background: var(--gray-100);
		border-radius: var(--radius-full);
		padding: 0 6px;
		margin-left: 4px;
	}
	.paper {
		background: var(--color-surface);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-lg);
		padding: var(--space-5);
		margin-bottom: var(--space-4);
	}
	.sub {
		color: var(--color-text-muted);
		font-size: var(--text-sm);
		margin-bottom: var(--space-3);
	}
	@media print {
		.bar,
		.sections,
		:global(.ph),
		:global(.alert) {
			display: none !important;
		}
	}
</style>
