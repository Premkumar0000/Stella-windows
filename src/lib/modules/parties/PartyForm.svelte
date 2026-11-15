<script lang="ts">
	import { onMount } from 'svelte';
	import Modal from '#lib/components/Modal.svelte';
	import TextField from '#lib/components/TextField.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	import Button from '#lib/components/Button.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import Segmented from '#lib/components/Segmented.svelte';
	import { errorMessage } from '#lib/services/ipc.ts';
	import { parseRupees, rupeesText } from '#lib/format/input.ts';
	import { todayIso } from '#lib/format/money.ts';
	import { getStates } from '#lib/stores/reference.ts';
	import type { GstTreatment, IndianState, Party, PartyType } from '#lib/types/api.ts';
	import { createParty, updateParty } from './api.ts';

	interface Props {
		open: boolean;
		party?: Party | null;
		defaultType?: PartyType;
		initialName?: string;
		onclose: () => void;
		onsaved: (p: Party) => void;
	}
	let { open, party = null, defaultType = 'customer', initialName = '', onclose, onsaved }: Props = $props();

	let states = $state<IndianState[]>([]);
	let name = $state('');
	let partyType = $state<PartyType>('customer');
	let gstTreatment = $state<GstTreatment>('unregistered');
	let gstin = $state('');
	let stateCode = $state('');
	let phone = $state('');
	let email = $state('');
	let billingAddress = $state('');
	let shippingAddress = $state('');
	let creditDays = $state('');
	let creditLimit = $state('');
	let opening = $state('');
	let openingSide = $state<'receivable' | 'payable'>('receivable');
	let busy = $state(false);
	let error = $state<string | null>(null);

	const needsGstin = $derived(['registered', 'composition', 'sez'].includes(gstTreatment));
	const editing = $derived(party !== null);

	onMount(async () => {
		states = await getStates().catch(() => []);
	});

	// Reset the form each time it opens.
	$effect(() => {
		if (!open) return;
		error = null;
		name = party?.name ?? initialName;
		partyType = party?.partyType ?? defaultType;
		gstTreatment = party?.gstTreatment ?? 'unregistered';
		gstin = party?.gstin ?? '';
		stateCode = party?.stateCode ?? '';
		phone = party?.phone ?? '';
		email = party?.email ?? '';
		billingAddress = party?.billingAddress ?? '';
		shippingAddress = party?.shippingAddress ?? '';
		creditDays = party?.creditDays != null ? String(party.creditDays) : '';
		creditLimit = party?.creditLimit != null ? rupeesText(party.creditLimit) : '';
		opening = '';
		openingSide = partyType === 'supplier' ? 'payable' : 'receivable';
	});

	const blank = (s: string) => (s.trim() === '' ? null : s.trim());

	async function save(e: SubmitEvent) {
		e.preventDefault();
		error = null;
		const openingPaise = parseRupees(opening);
		const limit = creditLimit.trim() ? parseRupees(creditLimit) : null;
		if (openingPaise === null || (creditLimit.trim() && limit === null)) {
			error = 'Check the amounts — use numbers like 1500 or 1500.50';
			return;
		}
		const days = creditDays.trim() ? Number(creditDays) : null;
		if (days !== null && !Number.isInteger(days)) {
			error = 'Credit period must be a whole number of days';
			return;
		}
		busy = true;
		try {
			const input = {
				name,
				partyType,
				gstTreatment,
				gstin: needsGstin ? blank(gstin) : null,
				stateCode: needsGstin ? null : blank(stateCode),
				phone: blank(phone),
				email: blank(email),
				billingAddress: blank(billingAddress),
				shippingAddress: blank(shippingAddress),
				creditLimit: limit,
				creditDays: days,
				openingBalance: openingSide === 'receivable' ? openingPaise : -openingPaise,
				openingDate: todayIso()
			};
			const saved = party ? await updateParty(party.id, input) : await createParty(input);
			onsaved(saved);
		} catch (err) {
			error = errorMessage(err);
		} finally {
			busy = false;
		}
	}
</script>

<Modal {open} title={editing ? 'Edit party' : 'Add party'} {onclose} width={640}>
	<form id="party-form" onsubmit={save} novalidate>
		{#if error}<Alert tone="danger">{error}</Alert>{/if}
		<TextField label="Party name" bind:value={name} required maxlength={120} />
		<div class="row">
			<div class="field">
				<span class="lbl">Type</span>
				<Segmented
					label="Party type"
					bind:value={partyType}
					options={[
						{ value: 'customer', label: 'Customer' },
						{ value: 'supplier', label: 'Supplier' },
						{ value: 'both', label: 'Both' }
					]}
				/>
			</div>
			<SelectField
				label="GST type"
				bind:value={gstTreatment}
				options={[
					{ value: 'unregistered', label: 'Unregistered business' },
					{ value: 'consumer', label: 'Consumer' },
					{ value: 'registered', label: 'Registered business (regular)' },
					{ value: 'composition', label: 'Registered (composition)' },
					{ value: 'sez', label: 'SEZ' },
					{ value: 'overseas', label: 'Overseas' }
				]}
			/>
		</div>
		<div class="row">
			{#if needsGstin}
				<TextField label="GSTIN" bind:value={gstin} required maxlength={15} autocapitalize="characters" spellcheck={false} hint="State is taken from the GSTIN" />
			{:else if gstTreatment !== 'overseas'}
				<SelectField
					label="State (place of supply)"
					bind:value={stateCode}
					placeholder="Same as your business"
					options={states.map((s) => ({ value: s.code, label: `${s.name} (${s.code})` }))}
				/>
			{/if}
			<TextField label="Phone" type="tel" bind:value={phone} maxlength={14} />
		</div>
		<div class="row">
			<TextField label="Email" type="email" bind:value={email} maxlength={254} />
			<TextField label="Credit period (days)" bind:value={creditDays} inputmode="numeric" maxlength={4} />
		</div>
		<TextField label="Billing address" bind:value={billingAddress} maxlength={300} />
		<TextField label="Shipping address" bind:value={shippingAddress} maxlength={300} />
		<div class="row">
			<TextField label="Credit limit (₹)" bind:value={creditLimit} inputmode="decimal" />
			{#if !editing}
				<TextField label="Opening balance (₹)" bind:value={opening} inputmode="decimal" hint="Amount outstanding today" />
			{/if}
		</div>
		{#if !editing && opening.trim() && opening.trim() !== '0'}
			<Segmented
				label="Opening balance direction"
				bind:value={openingSide}
				options={[
					{ value: 'receivable', label: 'They owe me' },
					{ value: 'payable', label: 'I owe them' }
				]}
			/>
		{/if}
	</form>
	{#snippet footer()}
		<Button variant="secondary" onclick={onclose}>Cancel</Button>
		<Button type="submit" form="party-form" loading={busy} disabled={!name.trim()}>Save party</Button>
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
</style>
