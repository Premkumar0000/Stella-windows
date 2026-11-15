<script lang="ts">
	// Lightweight SVG bar chart (no chart library). Values are integer paise.
	import { formatPaise, formatPaiseCompact } from '#lib/format/money.ts';

	interface Point {
		label: string;
		value: number;
		secondary?: number;
		title: string;
	}
	interface Props {
		points: Point[];
		height?: number;
		primaryLabel: string;
		secondaryLabel?: string;
	}
	let { points, height = 220, primaryLabel, secondaryLabel }: Props = $props();

	const W = 720;
	const PAD = { top: 12, right: 8, bottom: 28, left: 56 };
	const innerW = W - PAD.left - PAD.right;
	const innerH = $derived(height - PAD.top - PAD.bottom);

	function niceMax(v: number): number {
		if (v <= 0) return 100_00;
		const p = 10 ** Math.floor(Math.log10(v));
		const n = v / p;
		return (n <= 1 ? 1 : n <= 2 ? 2 : n <= 5 ? 5 : 10) * p;
	}
	const max = $derived(niceMax(Math.max(...points.map((p) => Math.max(p.value, p.secondary ?? 0)), 0)));
	const ticks = $derived([0, 0.25, 0.5, 0.75, 1].map((f) => Math.round(max * f)));
	const slot = $derived(points.length ? innerW / points.length : innerW);
	const hasSecondary = $derived(points.some((p) => p.secondary !== undefined));
	const barW = $derived(Math.max(2, Math.min(28, slot * (hasSecondary ? 0.34 : 0.6))));
	const labelEvery = $derived(Math.ceil(points.length / 12));
	const y = (v: number) => PAD.top + innerH - (v / max) * innerH;
	let hover = $state<number | null>(null);
</script>

<figure class="chart">
	<svg viewBox="0 0 {W} {height}" role="img" aria-label="{primaryLabel} chart">
		{#each ticks as t (t)}
			<line x1={PAD.left} x2={W - PAD.right} y1={y(t)} y2={y(t)} class="grid" />
			<text x={PAD.left - 8} y={y(t)} class="axis" text-anchor="end" dominant-baseline="middle">{formatPaiseCompact(t)}</text>
		{/each}
		{#each points as p, i (i)}
			{@const cx = PAD.left + slot * i + slot / 2}
			<g
				role="presentation"
				onmouseenter={() => (hover = i)}
				onmouseleave={() => (hover = null)}
			>
				<rect x={PAD.left + slot * i} y={PAD.top} width={slot} height={innerH} class="hit" class:hovered={hover === i} />
				<rect
					x={hasSecondary ? cx - barW - 1 : cx - barW / 2}
					y={y(p.value)}
					width={barW}
					height={Math.max(0, PAD.top + innerH - y(p.value))}
					rx="3"
					class="bar"
				/>
				{#if hasSecondary}
					<rect
						x={cx + 1}
						y={y(p.secondary ?? 0)}
						width={barW}
						height={Math.max(0, PAD.top + innerH - y(p.secondary ?? 0))}
						rx="3"
						class="bar2"
					/>
				{/if}
				{#if i % labelEvery === 0}
					<text x={cx} y={height - 8} class="axis" text-anchor="middle">{p.label}</text>
				{/if}
			</g>
		{/each}
	</svg>
	{#if hover !== null && points[hover]}
		{@const p = points[hover] as Point}
		<div class="tip" style:left="{((PAD.left + slot * hover + slot / 2) / W) * 100}%">
			<strong>{p.title}</strong>
			<span><i class="sw a"></i>{primaryLabel}: {formatPaise(p.value)}</span>
			{#if secondaryLabel && p.secondary !== undefined}
				<span><i class="sw b"></i>{secondaryLabel}: {formatPaise(p.secondary)}</span>
			{/if}
		</div>
	{/if}
	<figcaption>
		<span><i class="sw a"></i>{primaryLabel}</span>
		{#if secondaryLabel}<span><i class="sw b"></i>{secondaryLabel}</span>{/if}
	</figcaption>
</figure>

<style>
	.chart {
		margin: 0;
		position: relative;
	}
	svg {
		width: 100%;
		height: auto;
		display: block;
	}
	.grid {
		stroke: var(--gray-100);
	}
	.axis {
		font-size: 11px;
		fill: var(--color-text-subtle);
		font-variant-numeric: tabular-nums;
	}
	.hit {
		fill: transparent;
	}
	.hit.hovered {
		fill: var(--gray-50);
	}
	.bar {
		fill: var(--green-900);
	}
	.bar2 {
		fill: var(--lime-500);
	}
	.tip {
		position: absolute;
		top: 0;
		transform: translateX(-50%);
		background: var(--gray-900);
		color: #fff;
		border-radius: var(--radius-md);
		padding: 6px 10px;
		font-size: var(--text-xs);
		display: grid;
		gap: 2px;
		pointer-events: none;
		white-space: nowrap;
		box-shadow: var(--shadow-md);
	}
	figcaption {
		display: flex;
		gap: var(--space-4);
		font-size: var(--text-xs);
		color: var(--color-text-muted);
		margin-top: var(--space-2);
	}
	.sw {
		display: inline-block;
		width: 10px;
		height: 10px;
		border-radius: 2px;
		margin-right: 6px;
		vertical-align: -1px;
	}
	.sw.a {
		background: var(--green-900);
	}
	.sw.b {
		background: var(--lime-500);
	}
</style>
