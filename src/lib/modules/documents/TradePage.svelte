<script lang="ts">
	import { page } from '$app/state';
	import { goto } from '$app/navigation';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import Button from '#lib/components/Button.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import { app } from '#lib/stores/session.svelte.ts';
	import type { DocType } from '#lib/types/api.ts';
	import DocumentList from './DocumentList.svelte';
	import PaymentsList from './PaymentsList.svelte';
	import { KINDS, PURCHASE_TABS, SALE_TABS, isDocType } from './kinds.ts';

	interface Props {
		side: 'sale' | 'purchase';
	}
	let { side }: Props = $props();
	const tabs = $derived(side === 'sale' ? SALE_TABS : PURCHASE_TABS);
	const paymentsTab = 'payments';
	const tab = $derived.by(() => {
		const t = page.url.searchParams.get('tab');
		if (t === paymentsTab) return paymentsTab;
		return isDocType(t) && tabs.includes(t) ? t : (tabs[0] as DocType);
	});
	const canCreate = $derived(app.can(side === 'sale' ? 'sales.create' : 'purchases.create'));
	const primary = $derived(tabs[0] as DocType);

	function onkeydown(e: KeyboardEvent) {
		if (e.altKey && !e.ctrlKey && !e.metaKey && canCreate) {
			const k = e.key.toLowerCase();
			if ((side === 'sale' && k === 's') || (side === 'purchase' && k === 'p')) {
				e.preventDefault();
				void goto(`/documents/new?type=${primary}`);
			}
		}
	}
</script>

<svelte:window {onkeydown} />

<PageHeader title={side === 'sale' ? 'Sales' : 'Purchases'} subtitle={side === 'sale' ? 'Invoices, estimates, orders, challans, returns and payments received' : 'Bills, purchase orders, returns and payments made'}>
	{#snippet actions()}
		{#if canCreate}
			<Button onclick={() => goto(`/documents/new?type=${primary}`)}>
				<Icon name="plus" size={16} /> New {KINDS[primary].label.toLowerCase()} <kbd>Alt {side === 'sale' ? 'S' : 'P'}</kbd>
			</Button>
		{/if}
	{/snippet}
</PageHeader>

<nav class="tabs" aria-label="Document types">
	{#each tabs as t (t)}
		<a href="?tab={t}" class:on={tab === t} aria-current={tab === t ? 'page' : undefined}>{KINDS[t].plural}</a>
	{/each}
	<a href="?tab={paymentsTab}" class:on={tab === paymentsTab}>{side === 'sale' ? 'Payments in' : 'Payments out'}</a>
</nav>

{#if tab === paymentsTab}
	<PaymentsList direction={side === 'sale' ? 'in' : 'out'} />
{:else}
	<DocumentList docType={tab as DocType} {canCreate} />
{/if}

<style>
	.tabs {
		display: flex;
		gap: var(--space-1);
		margin-bottom: var(--space-4);
		border-bottom: 1px solid var(--color-border);
	}
	.tabs a {
		padding: var(--space-2) var(--space-3);
		text-decoration: none;
		color: var(--color-text-muted);
		font-weight: var(--weight-medium);
		border-bottom: 2px solid transparent;
		margin-bottom: -1px;
	}
	.tabs a:hover {
		color: var(--color-text);
	}
	.tabs a.on {
		color: var(--green-900);
		border-bottom-color: var(--green-900);
	}
	kbd {
		font-family: var(--font-sans);
		font-size: var(--text-xs);
		opacity: 0.75;
	}
</style>
