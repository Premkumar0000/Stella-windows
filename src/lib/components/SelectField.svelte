<script lang="ts">
	import type { HTMLSelectAttributes } from 'svelte/elements';

	interface Option {
		value: string;
		label: string;
	}
	interface Props extends Omit<HTMLSelectAttributes, 'value'> {
		label: string;
		value: string;
		options: Option[];
		placeholder?: string;
		error?: string | undefined;
		hint?: string | undefined;
	}
	let { label, value = $bindable(), options, placeholder, error, hint, id, required, ...rest }: Props = $props();
	const uid = $props.id();
	const selectId = $derived(id ?? `s-${uid}`);
</script>

<div class="field">
	<label for={selectId}>
		{label}{#if required}<span class="req" aria-hidden="true"> *</span>{/if}
	</label>
	<select
		id={selectId}
		bind:value
		{required}
		aria-invalid={error ? 'true' : undefined}
		aria-describedby={error || hint ? `${selectId}-msg` : undefined}
		{...rest}
	>
		{#if placeholder}<option value="" disabled>{placeholder}</option>{/if}
		{#each options as o (o.value)}
			<option value={o.value}>{o.label}</option>
		{/each}
	</select>
	{#if error}
		<p class="msg error" id="{selectId}-msg">{error}</p>
	{:else if hint}
		<p class="msg" id="{selectId}-msg">{hint}</p>
	{/if}
</div>

<style>
	.field {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
		min-width: 0;
	}
	label {
		font-size: var(--text-sm);
		font-weight: var(--weight-medium);
		color: var(--gray-700);
	}
	.req {
		color: var(--danger-600);
	}
	select {
		height: var(--control-height);
		padding: 0 var(--space-3);
		border: 1px solid var(--color-border-strong);
		border-radius: var(--radius-md);
		background: var(--color-surface);
	}
	select:focus {
		outline: none;
		border-color: var(--color-focus);
		box-shadow: 0 0 0 3px rgb(47 155 111 / 0.18);
	}
	select[aria-invalid='true'] {
		border-color: var(--danger-600);
	}
	.msg {
		font-size: var(--text-xs);
		color: var(--color-text-muted);
	}
	.msg.error {
		color: var(--danger-600);
	}
</style>
