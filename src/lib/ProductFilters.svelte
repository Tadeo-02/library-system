<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { ProductOptions } from './api.ts';
	import { MERCH_GROUPS, noFilters, type FilterChoice } from './product.ts';

	interface Props {
		choice: FilterChoice;
		options: ProductOptions | null;
		/** Extra controls on the first row. */
		children?: Snippet;
	}
	let { choice = $bindable(), options, children }: Props = $props();

	const merch = $derived(choice.kind === 'other');
	// Only the filters that make sense for the kind picked: no series for a cup, no category for a book.
	const groups = $derived(
		(merch
			? MERCH_GROUPS.flatMap((key) => options?.tag_groups.find((g) => g.key === key) ?? [])
			: (options?.tag_groups.filter((g) => g.key !== 'category' || choice.kind === '') ?? [])
		).filter((g) => g.tags.some((t) => t.products))
	);
	const filtered = $derived(
		choice.kind !== '' ||
			choice.publisher !== '' ||
			choice.series !== '' ||
			Object.values(choice.tags).some((id) => id !== '')
	);
</script>

<div class="row first">
	<input
		type="search"
		bind:value={choice.query}
		placeholder="Buscar por título, autor, serie, ISBN o código de barras"
		aria-label="Buscar productos"
	/>
	{@render children?.()}
</div>
<div class="more">
	<select bind:value={choice.kind} aria-label="Clase">
		<option value="">Clase: todo</option>
		<option value="book">Libros</option>
		<option value="comic">Cómics</option>
		<option value="other">Merch</option>
	</select>
	{#if options?.publishers.length && !merch}
		<select bind:value={choice.publisher} aria-label="Editorial">
			<option value="">Editorial: todas</option>
			{#each options.publishers as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
		</select>
	{/if}
	{#if options?.series.length && !merch}
		<select bind:value={choice.series} aria-label="Serie">
			<option value="">Serie: todas</option>
			{#each options.series as s (s)}<option value={s}>{s}</option>{/each}
		</select>
	{/if}
	{#each groups as g (g.key)}
		<select
			aria-label={g.name}
			value={choice.tags[g.key] ?? ''}
			onchange={(e) => {
				const id = e.currentTarget.value;
				choice.tags = { ...choice.tags, [g.key]: id ? Number(id) : '' };
			}}
		>
			<option value="">{g.name}: todo</option>
			{#each g.tags.filter((t) => t.products) as t (t.id)}
				<option value={t.id}>{t.name} ({t.products})</option>
			{/each}
		</select>
	{/each}
	<button
		class="secondary"
		disabled={!filtered}
		onclick={() => (choice = { ...noFilters(), query: choice.query })}
	>
		Limpiar filtros
	</button>
</div>

<style>
	.first {
		margin-bottom: 6px;
	}
	.first input {
		flex: 1;
		min-width: 180px;
	}
	.more {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(132px, 1fr));
		gap: 6px;
		margin-bottom: 10px;
	}
	.more select {
		min-width: 0;
		width: 100%;
	}
</style>
