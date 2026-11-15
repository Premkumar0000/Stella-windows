<script lang="ts">
	import { formatIsoDate, formatPaise, formatQty, formatRate } from '#lib/format/money.ts';
	import type { Cell, Report } from '#lib/types/api.ts';
	import Pager from './Pager.svelte';

	interface Props {
		report: Report;
		compact?: boolean;
	}
	let { report, compact = false }: Props = $props();
	const PAGE = 100;
	let page = $state(0);
	$effect(() => {
		void report;
		page = 0;
	});
	// While printing, show every row (the pager is hidden on paper).
	let printing = $state(false);
	$effect(() => {
		const on = () => (printing = true);
		const off = () => (printing = false);
		window.addEventListener('stella-print-start', on);
		window.addEventListener('pointerdown', off);
		window.addEventListener('keydown', off);
		return () => {
			window.removeEventListener('stella-print-start', on);
			window.removeEventListener('pointerdown', off);
			window.removeEventListener('keydown', off);
		};
	});
	const start = $derived(printing ? 0 : page * PAGE);
	const visible = $derived(printing ? report.rows : report.rows.slice(start, start + PAGE));

	function fmt(v: Cell, kind: string): string {
		if (v === null || v === undefined) return '';
		if (typeof v === 'number') {
			if (kind === 'money') return formatPaise(v);
			if (kind === 'qty') return formatQty(v);
			if (kind === 'percent') return formatRate(v);
			return String(v);
		}
		if (kind === 'date' && /^\d{4}-\d{2}-\d{2}$/.test(v)) return formatIsoDate(v);
		return v;
	}
	const numeric = (k: string) => k === 'money' || k === 'qty' || k === 'percent';
</script>

<div class="rt" class:compact>
	{#if report.rows.length === 0}
		<p class="empty">No data for this period.</p>
	{:else}
		<table>
			<thead>
				<tr>{#each report.columns as c (c.key)}<th class:r={numeric(c.kind)}>{c.label}</th>{/each}</tr>
			</thead>
			<tbody>
				{#each visible as row, vi (start + vi)}
					{@const i = start + vi}
					<tr class:em={report.emphasis.includes(i)}>
						{#each report.columns as c, j (c.key)}
							<td class:r={numeric(c.kind)} class:num={numeric(c.kind)} class:nowrap={c.kind === 'date'} class:indent={typeof row[j] === 'string' && (row[j] as string).startsWith('    ')} class:neg={typeof row[j] === 'number' && (row[j] as number) < 0 && c.kind === 'money'}>{fmt(row[j] ?? null, c.kind)}</td>
						{/each}
					</tr>
				{/each}
			</tbody>
			{#if report.totals}
				<tfoot>
					<tr>
						{#each report.columns as c, j (c.key)}
							<td class:r={numeric(c.kind)} class:num={numeric(c.kind)}>{fmt(report.totals[j] ?? null, j === 0 ? 'text' : c.kind)}</td>
						{/each}
					</tr>
				</tfoot>
			{/if}
		</table>
		<div class="noprint"><Pager {page} pageSize={PAGE} shown={visible.length} hasMore={start + PAGE < report.rows.length} total={report.rows.length} onchange={(p) => (page = p)} /></div>
	{/if}
	{#if report.note}<p class="note">{report.note}</p>{/if}
</div>

<style>
	/* Fit to the available width: text wraps, numbers never do. A horizontal scrollbar only
	   appears as a last resort on very narrow windows. */
	.rt {
		overflow-x: auto;
		max-height: calc(100vh - 330px);
		overflow-y: auto;
	}
	table {
		width: 100%;
		border-collapse: collapse;
		font-size: var(--text-sm);
		table-layout: auto;
	}
	th {
		text-align: left;
		color: var(--green-900);
		background: var(--lime-50);
		padding: var(--space-2) var(--space-3);
		position: sticky;
		top: 0;
		z-index: 1;
		vertical-align: bottom;
	}
	td {
		padding: 7px var(--space-3);
		border-bottom: 1px solid var(--gray-100);
		white-space: normal;
		overflow-wrap: anywhere;
		vertical-align: top;
	}
	td.r,
	td.nowrap {
		white-space: nowrap;
		overflow-wrap: normal;
	}
	td.indent {
		white-space: pre-wrap;
	}
	.compact td,
	.compact th {
		padding: 4px var(--space-2);
		font-size: var(--text-xs);
	}
	.r {
		text-align: right;
	}
	.neg {
		color: var(--danger-600);
	}
	tr.em td {
		font-weight: var(--weight-semibold);
		background: var(--gray-25);
	}
	tfoot td {
		font-weight: var(--weight-bold);
		border-top: 2px solid var(--green-900);
		border-bottom: 0;
	}
	.empty {
		padding: var(--space-8);
		text-align: center;
		color: var(--color-text-muted);
	}
	@media print {
		.noprint {
			display: none;
		}
		/* Fit wide tables on the page instead of clipping them. */
		.rt {
			overflow: visible;
			max-height: none;
		}
		table {
			font-size: 8.5pt;
		}
		th,
		td {
			padding: 3px 5px;
			white-space: normal;
		}
		th {
			position: static;
		}
	}
	.note {
		font-size: var(--text-xs);
		color: var(--color-text-subtle);
		padding: var(--space-2) var(--space-3);
	}
</style>
