<script lang="ts">
	import type { Snippet } from 'svelte';
	import { onMount } from 'svelte';
	import Logo from '#lib/components/Logo.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import { app } from '#lib/stores/session.svelte.ts';
	import SetupOwner from '#lib/modules/authentication/SetupOwner.svelte';
	import Login from '#lib/modules/authentication/Login.svelte';
	import LockScreen from '#lib/modules/authentication/LockScreen.svelte';
	import CreateBusiness from '#lib/modules/business/CreateBusiness.svelte';
	import AppShell from './AppShell.svelte';

	interface Props {
		children: Snippet;
	}
	let { children }: Props = $props();

	onMount(() => {
		void app.refresh();
	});

	const status = $derived(app.status);
	const session = $derived(app.session);
</script>

{#if app.loadError}
	<div class="center">
		<div class="box">
			<Logo height={40} />
			<Alert tone="danger" title="Stella could not start">{app.loadError}</Alert>
		</div>
	</div>
{:else if !status}
	<div class="center" aria-busy="true"><Logo variant="mark" height={56} /></div>
{:else if !status.ready}
	<div class="center">
		<div class="box">
			<Logo height={40} />
			<Alert tone="danger" title="Your data could not be opened">
				{status.error?.message} Your data has not been changed.
			</Alert>
		</div>
	</div>
{:else if !status.hasOwner}
	<SetupOwner />
{:else if !session}
	<Login />
{:else if session.locked}
	<LockScreen />
{:else if !session.business}
	<CreateBusiness />
{:else}
	<AppShell>{@render children()}</AppShell>
{/if}

<style>
	.center {
		height: 100%;
		display: grid;
		place-items: center;
		padding: var(--space-8);
	}
	.box {
		max-width: 480px;
		display: grid;
		gap: var(--space-5);
	}
	.box > :global(img) {
		justify-self: start;
	}
</style>
