<script lang="ts">
	import Icon from './Icon.svelte';
	interface Props {
		value: string;
		placeholder?: string;
		oninput?: () => void;
	}
	let { value = $bindable(), placeholder = 'Search', oninput }: Props = $props();
</script>

<label class="search">
	<Icon name="search" size={16} />
	<span class="visually-hidden">{placeholder}</span>
	<input type="search" bind:value {placeholder} {oninput} spellcheck={false} />
</label>

<style>
	.search {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		height: var(--control-height);
		padding: 0 var(--space-3);
		border: 1px solid var(--color-border-strong);
		border-radius: var(--radius-md);
		background: var(--color-surface);
		color: var(--color-text-subtle);
		min-width: 0;
	}
	.search:focus-within {
		border-color: var(--color-focus);
		box-shadow: 0 0 0 3px rgb(47 155 111 / 0.18);
	}
	input {
		border: 0;
		outline: none;
		background: none;
		flex: 1;
		min-width: 0;
		color: var(--color-text);
	}
</style>
