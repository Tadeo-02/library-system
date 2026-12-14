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
		Kind
		<select bind:value={kind}>
			<option value="book">Book</option>
			<option value="comic">Comic</option>
			<option value="other">Other</option>
		</select>
	</label>
	<label>Title <input bind:value={title} required /></label>
	<label>Authors <input bind:value={authors} /></label>
	<label>ISBN <input bind:value={isbn} /></label>
	<label>Barcode <input bind:value={barcode} /></label>
	<label>Series <input bind:value={series} /></label>
	<label>Issue / volume <input bind:value={issue} /></label>
	<label>Price <input class="num" bind:value={price} required /></label>
	{#if withStock}
		<label>Initial stock <input class="num" type="number" min="0" bind:value={stock} /></label>
	{/if}
	<div><button>{submitLabel}</button></div>
</form>

<style>
	.grid {
		display: grid;
		grid-template-columns: 1fr;
		gap: 4px;
	}
	label {
		display: grid;
		grid-template-columns: 8em 1fr;
		align-items: center;
	}
</style>
