<script lang="ts">
	import Modal from '#lib/components/Modal.svelte';
	import TextField from '#lib/components/TextField.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	import Button from '#lib/components/Button.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import { errorMessage } from '#lib/services/ipc.ts';
	import { parseRupees, rupeesText } from '#lib/format/input.ts';
	import { formatPaise, todayIso } from '#lib/format/money.ts';
	import { PAYMENT_MODES } from '#lib/format/labels.ts';
	import { listMoneyAccounts } from '#lib/modules/banking/api.ts';
	import type { MoneyAccount, PaymentMode } from '#lib/types/api.ts';
	import { recordPayment } from './api.ts';

	interface Props {
		open: boolean;
		/** 'in' = received from a customer, 'out' = paid to a supplier. */
		direction?: 'in' | 'out';
		partyId: string;
		partyName: string;
		/** Suggested amount in paise (e.g. invoice balance). */
		suggested: number;
		/** Apply to this invoice only; otherwise oldest invoices are settled first. */
		documentId?: string | null;
		onclose: () => void;
		onsaved: () => void;
	}
	let { open, direction = 'in', partyId, partyName, suggested, documentId = null, onclose, onsaved }: Props = $props();
	const incoming = $derived(direction === 'in');

	let amount = $state('');
	let mode = $state<PaymentMode>('cash');
	let bankAccountId = $state('');
	let reference = $state('');
	let date = $state(todayIso());
	let banks = $state<MoneyAccount[]>([]);
	let busy = $state(false);
	let error = $state<string | null>(null);

	$effect(() => {
		if (!open) return;
		amount = suggested > 0 ? rupeesText(suggested) : '';
		mode = 'cash';
		reference = '';
		date = todayIso();
		error = null;
		listMoneyAccounts()
			.then((a) => {
				banks = a.filter((x) => x.kind === 'bank');
				bankAccountId = banks[0]?.accountId ?? '';
			})
			.catch(() => (banks = []));
	});

	async function save(e: SubmitEvent) {
		e.preventDefault();
		const paise = parseRupees(amount);
		if (!paise) {
			error = 'Enter the amount';
			return;
		}
		busy = true;
		error = null;
		try {
			await recordPayment(direction, {
				partyId,
				paymentDate: date,
				amount: paise,
				mode,
				bankAccountId: mode === 'cash' ? null : bankAccountId || null,
				reference: reference.trim() || null,
				notes: null,
				allocations: documentId ? [{ documentId, amount: Math.min(paise, suggested) }] : []
			});
			onsaved();
		} catch (err) {
			error = errorMessage(err);
		} finally {
			busy = false;
		}
	}
</script>

<Modal {open} title={incoming ? 'Receive payment' : 'Make payment'} {onclose} width={480}>
	<form id="pay-form" onsubmit={save} novalidate>
		<p class="who">{incoming ? 'From' : 'To'} <strong>{partyName}</strong>{#if suggested > 0} · due {formatPaise(suggested)}{/if}</p>
		{#if error}<Alert tone="danger">{error}</Alert>{/if}
		<div class="row">
			<TextField label="Amount (₹)" bind:value={amount} inputmode="decimal" required />
			<TextField label="Date" type="date" bind:value={date} required />
		</div>
		<SelectField label={incoming ? 'Received by' : 'Paid by'} bind:value={mode} options={PAYMENT_MODES} />
		{#if mode !== 'cash'}
			{#if banks.length === 0}
				<Alert tone="warning">Add a bank account in Cash & Bank first, or choose Cash.</Alert>
			{:else}
				<SelectField label={incoming ? 'Into account' : 'From account'} bind:value={bankAccountId} options={banks.map((b) => ({ value: b.accountId, label: b.name }))} />
			{/if}
			<TextField label={mode === 'cheque' ? 'Cheque number' : 'Reference (UPI / transaction ID)'} bind:value={reference} maxlength={40} />
		{/if}
		<p class="note">Stella records this payment. It does not connect to your bank or move money.</p>
	</form>
	{#snippet footer()}
		<Button variant="secondary" onclick={onclose}>Cancel</Button>
		<Button type="submit" form="pay-form" loading={busy} disabled={mode !== 'cash' && !bankAccountId}>Save payment</Button>
	{/snippet}
</Modal>

<style>
	form {
		display: grid;
		gap: var(--space-4);
	}
	.row {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: var(--space-3);
	}
	.who {
		color: var(--color-text-muted);
	}
	.note {
		font-size: var(--text-xs);
		color: var(--color-text-subtle);
	}
</style>
