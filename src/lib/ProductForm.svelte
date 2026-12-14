<script lang="ts">
	import type { Kind, ProductFields } from './api.ts';
	import { parseCents } from './money.ts';

	interface Props {
		initial?: Partial<ProductFields>;
		withStock?: boolean;
		submitLabel: string;
		onsubmit: (fields: ProductFields, initialStock: number) => void;
	}
	let { initial = {}, withStock = false, submitLabel, onsubmit }: Props = $props();

	// Form state starts from `initial`; the parent remounts the form ({#key}) for another product.
	// svelte-ignore state_referenced_locally
	const start = initial;
	let kind = $state<Kind>(start.kind ?? 'book');
	let title = $state(start.title ?? '');
	let authors = $state(start.authors ?? '');
	let isbn = $state(start.isbn ?? '');
	let barcode = $state(start.barcode ?? '');
	let series = $state(start.series ?? '');
	let issue = $state(start.issue_number ?? '');
	let price = $state(start.price_cents != null ? (start.price_cents / 100).toFixed(2) : '');
	let stock = $state('0');
	let error = $state('');

	function submit(e: SubmitEvent) {
		e.preventDefault();
		const cents = parseCents(price);
		if (cents === null) {
			error = 'Price is not a valid amount';
			return;
		}
		error = '';
		onsubmit(
			{ kind, title, authors, isbn, barcode, series, issue_number: issue, price_cents: cents },
			Number(stock) || 0
		);
	}
</script>

<form onsubmit={submit} class="grid">
	{#if error}<p class="error">{error}</p>{/if}
	<label>
		<span class="label">Kind</span>
		<select bind:value={kind}>
			<option value="book">Book</option>
			<option value="comic">Comic</option>
			<option value="other">Other</option>
		</select>
	</label>
	<label><span class="label">Title</span> <input bind:value={title} required /></label>
	<label><span class="label">Authors</span> <input bind:value={authors} /></label>
	<label><span class="label">ISBN</span> <input bind:value={isbn} /></label>
	<label><span class="label">Barcode</span> <input bind:value={barcode} /></label>
	<label><span class="label">Series</span> <input bind:value={series} /></label>
	<label><span class="label">Issue / volume</span> <input bind:value={issue} /></label>
	<label><span class="label">Price</span> <input class="num" bind:value={price} required /></label>
	{#if withStock}
		<label>
			<span class="label">Initial stock</span>
			<input class="num" type="number" min="0" bind:value={stock} />
		</label>
	{/if}
	<div class="actions"><button>{submitLabel}</button></div>
</form>

<style>
	.grid {
		display: grid;
		grid-template-columns: 1fr;
		gap: 6px;
	}
	label {
		display: grid;
		grid-template-columns: 8em 1fr;
		align-items: center;
	}
	label input.num {
		width: auto;
	}
	.actions {
		display: flex;
		justify-content: flex-end;
		margin-top: 4px;
	}
</style>
