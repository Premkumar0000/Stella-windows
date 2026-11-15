<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import AuthLayout from '#lib/layouts/AuthLayout.svelte';
	import TextField from '#lib/components/TextField.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	import Button from '#lib/components/Button.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import { errorMessage } from '#lib/services/ipc.ts';
	import { todayIso } from '#lib/format/money.ts';
	import { app } from '#lib/stores/session.svelte.ts';
	import type { GstRegistration, IndianState } from '#lib/types/api.ts';
	import { createBusiness, listStates } from './api';

	const MONTHS = [
		'January', 'February', 'March', 'April', 'May', 'June',
		'July', 'August', 'September', 'October', 'November', 'December'
	];

	let states = $state<IndianState[]>([]);
	let name = $state('');
	let gstRegistration = $state<GstRegistration>('regular');
	let gstin = $state('');
	let stateCode = $state('');
	let addressLine1 = $state('');
	let city = $state('');
	let pincode = $state('');
	let phone = $state('');
	let email = $state('');
	let fyStartMonth = $state('4');
	let booksStartDate = $state(todayIso());
	let busy = $state(false);
	let error = $state<string | null>(null);

	const registered = $derived(gstRegistration !== 'unregistered');

	onMount(async () => {
		try {
			states = await listStates();
		} catch (e) {
			error = errorMessage(e);
		}
	});

	// Convenience only: pre-select the state from the GSTIN's first two digits. Rust re-validates.
	$effect(() => {
		const code = gstin.trim().slice(0, 2);
		if (registered && code.length === 2 && states.some((s) => s.code === code)) stateCode = code;
	});

	const blank = (s: string) => (s.trim() === '' ? null : s.trim());

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		error = null;
		try {
			const session = await createBusiness({
				name,
				legalName: null,
				gstRegistration,
				gstin: registered ? blank(gstin) : null,
				stateCode,
				addressLine1: blank(addressLine1),
				addressLine2: null,
				city: blank(city),
				pincode: blank(pincode),
				phone: blank(phone),
				email: blank(email),
				fyStartMonth: Number(fyStartMonth),
				booksStartDate
			});
			app.setSession(session);
			if (location.pathname !== '/') {
				await goto('/');
				location.reload();
			}
		} catch (err) {
			error = errorMessage(err);
		} finally {
			busy = false;
		}
	}
</script>

<AuthLayout title="Add your business" subtitle="These details appear on your invoices. You can change them later.">
	<form onsubmit={submit} novalidate>
		{#if error}<Alert tone="danger">{error}</Alert>{/if}
		<TextField label="Business name" bind:value={name} required maxlength={120} />
		<SelectField
			label="GST registration"
			bind:value={gstRegistration}
			options={[
				{ value: 'regular', label: 'Regular (GST registered)' },
				{ value: 'composition', label: 'Composition scheme' },
				{ value: 'unregistered', label: 'Not registered for GST' }
			]}
		/>
		{#if registered}
			<TextField
				label="GSTIN"
				bind:value={gstin}
				required
				maxlength={15}
				autocapitalize="characters"
				spellcheck={false}
				hint="15 characters, e.g. 27ABCDE1234F1Z5"
			/>
		{/if}
		<SelectField
			label="State"
			bind:value={stateCode}
			required
			placeholder="Choose state"
			options={states.map((s) => ({ value: s.code, label: `${s.name} (${s.code})` }))}
		/>
		<div class="row">
			<TextField label="City" bind:value={city} maxlength={60} />
			<TextField label="PIN code" bind:value={pincode} inputmode="numeric" maxlength={6} />
		</div>
		<TextField label="Address" bind:value={addressLine1} maxlength={200} />
		<div class="row">
			<TextField label="Phone" type="tel" bind:value={phone} maxlength={14} />
			<TextField label="Email" type="email" bind:value={email} maxlength={254} />
		</div>
		<div class="row">
			<SelectField
				label="Financial year starts in"
				bind:value={fyStartMonth}
				options={MONTHS.map((m, i) => ({ value: String(i + 1), label: m }))}
			/>
			<TextField label="Start books from" type="date" bind:value={booksStartDate} required />
		</div>
		<Button
			type="submit"
			size="lg"
			full
			loading={busy}
			disabled={!name.trim() || !stateCode || (registered && gstin.trim().length !== 15)}
		>
			Create business
		</Button>
	</form>
</AuthLayout>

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
</style>
