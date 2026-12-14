<script lang="ts">
	import type { Product } from './api.ts';
	import { editionLabel } from './product.ts';

	let { product }: { product: Product } = $props();
	const edition = $derived(editionLabel(product));
</script>

<span class="kind {product.kind}">{product.kind}</span>{product.title}
{#if edition}<span class="muted">· {edition}</span>{/if}
{#if product.is_preorder}<span class="kind preorder">Preorder</span>{/if}
