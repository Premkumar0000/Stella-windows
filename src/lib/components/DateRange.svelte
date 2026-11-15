<script lang="ts">
	import SelectField from './SelectField.svelte';
	import TextField from './TextField.svelte';

	interface Props {
		from: string;
		to: string;
		/** First month of the financial year (4 = April). */
		fyStart?: number;
		onchange: () => void;
	}
	let { from = $bindable(), to = $bindable(), fyStart = 4, onchange }: Props = $props();

	const pad = (n: number) => String(n).padStart(2, '0');
	const iso = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
	let preset = $state('this_month');

	function apply(p: string) {
		const now = new Date();
		const y = now.getFullYear();
		const m = now.getMonth();
		if (p === 'today') {
			from = to = iso(now);
		} else if (p === 'this_month') {
			from = iso(new Date(y, m, 1));
			to = iso(new Date(y, m + 1, 0));
		} else if (p === 'last_month') {
			from = iso(new Date(y, m - 1, 1));
			to = iso(new Date(y, m, 0));
		} else if (p === 'this_quarter') {
			const q = Math.floor(m / 3) * 3;
			from = iso(new Date(y, q, 1));
			to = iso(new Date(y, q + 3, 0));
		} else if (p === 'this_fy' || p === 'last_fy') {
			const startYear = (m + 1 >= fyStart ? y : y - 1) - (p === 'last_fy' ? 1 : 0);
			from = iso(new Date(startYear, fyStart - 1, 1));
			to = iso(new Date(startYear + 1, fyStart - 1, 0));
		}
		if (p !== 'custom') onchange();
	}
	$effect.pre(() => {
		if (!from || !to) apply(preset);
	});
</script>

<div class="dr">
	<SelectField
		label="Period"
		bind:value={preset}
		onchange={() => apply(preset)}
		options={[
			{ value: 'today', label: 'Today' },
			{ value: 'this_month', label: 'This month' },
			{ value: 'last_month', label: 'Last month' },
			{ value: 'this_quarter', label: 'This quarter' },
			{ value: 'this_fy', label: 'This financial year' },
			{ value: 'last_fy', label: 'Last financial year' },
			{ value: 'custom', label: 'Custom' }
		]}
	/>
	<TextField label="From" type="date" bind:value={from} onchange={() => { preset = 'custom'; onchange(); }} />
	<TextField label="To" type="date" bind:value={to} onchange={() => { preset = 'custom'; onchange(); }} />
</div>

<style>
	.dr {
		display: grid;
		grid-template-columns: 180px 150px 150px;
		gap: var(--space-2);
	}
</style>
