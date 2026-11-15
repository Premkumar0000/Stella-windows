<script lang="ts">
	import { page } from '$app/state';
	import Alert from '#lib/components/Alert.svelte';
	import DocumentForm from '#lib/modules/documents/DocumentForm.svelte';
	import { KINDS, isDocType } from '#lib/modules/documents/kinds.ts';

	const type = $derived(page.url.searchParams.get('type'));
	const from = $derived(page.url.searchParams.get('from'));
</script>

<svelte:head><title>New {isDocType(type) ? KINDS[type].label.toLowerCase() : 'document'} · Stella</title></svelte:head>
{#if isDocType(type)}
	{#key `${type}-${from}`}<DocumentForm docType={type} sourceId={from} />{/key}
{:else}
	<Alert tone="danger">Unknown document type.</Alert>
{/if}
