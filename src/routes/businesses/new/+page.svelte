<script lang="ts">
	import CreateBusiness from '#lib/modules/business/CreateBusiness.svelte';
</script>

<svelte:head><title>Add business · Stella</title></svelte:head>
<div class="wrap"><CreateBusiness /></div>

<style>
	.wrap {
		height: calc(100vh - 120px);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-lg);
		overflow: hidden;
	}
</style>
