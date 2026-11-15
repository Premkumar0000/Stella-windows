<script lang="ts">
	import { page } from '$app/state';
	import Alert from '#lib/components/Alert.svelte';
	import DocumentView from '#lib/modules/documents/DocumentView.svelte';
	import { getDocument } from '#lib/modules/documents/api.ts';
	import { errorMessage } from '#lib/services/ipc.ts';
	import type { Document } from '#lib/types/api.ts';

	let doc = $state<Document | null>(null);
	let error = $state<string | null>(null);
	$effect(() => {
		const id = page.params.id;
		if (!id) return;
		getDocument(id).then((d) => { doc = d; error = null; }).catch((e) => (error = errorMessage(e)));
	});
</script>

<svelte:head><title>{doc ? `#${doc.docNumber}` : 'Document'} · Stella</title></svelte:head>
{#if error}<Alert tone="danger">{error}</Alert>{:else if doc}{#key doc.id}<DocumentView {doc} />{/key}{/if}
