<script lang="ts">
	import {
		api,
		type Kind,
		type Movement,
		type Product,
		type ProductFields,
		type StockReason,
		localTime
	} from '#lib/api.ts';
	import { formatCents } from '#lib/money.ts';
	import ProductForm from '#lib/ProductForm.svelte';

	let query = $state('');
	let kind = $state<Kind | ''>('');
	let rows = $state<Product[]>([]);
	let selected = $state<Product | null>(null);
	let creating = $state(false);
	let movements = $state<Movement[]>([]);
	let error = $state('');
	let notice = $state('');

	let qty = $state('');
	let reason = $state<StockReason>('purchase');
	let note = $state('');

	async function load() {
		try {
			rows = await api.searchProducts(query, { kind: kind || null });
		} catch (e) {
			error = String(e);
		}
	}

	$effect(() => {
		void query;
		void kind;
		load();
	});

	async function select(p: Product) {
		creating = false;
		selected = p;
		notice = error = '';
		movements = await api.stockMovements(p.id);
	}

	async function save(fields: ProductFields) {
		if (!selected) return;
		try {
			selected = await api.updateProduct(selected.id, fields);
			notice = 'Saved.';
			error = '';
			await load();
		} catch (e) {
			error = String(e);
		}
	}

	async function create(fields: ProductFields, initialStock: number) {
		try {
			const p = await api.createProduct({ ...fields, initial_stock: initialStock });
			notice = `Added "${p.title}".`;
			error = '';
			await load();
			await select(p);
		} catch (e) {
			error = String(e);
		}
	}

	async function moveStock(e: SubmitEvent) {
		e.preventDefault();
		if (!selected) return;
		const n = Math.abs(Math.trunc(Number(qty)));
		if (!n) {
			error = 'Enter a quantity';
			return;
		}
		// Losses remove stock; adjustments use the sign typed.
		const delta = reason === 'loss' ? -n : reason === 'adjustment' ? Math.trunc(Number(qty)) : n;
		try {
			selected = await api.adjustStock(selected.id, delta, reason, note);
			movements = await api.stockMovements(selected.id);
			qty = note = '';
			notice = 'Stock updated.';
			error = '';
			await load();
		} catch (err) {
			error = String(err);
		}
	}
</script>

<div class="layout">
	<section class="list">
		<h1>Catalog</h1>
		<div class="row filters">
			<input
				type="search"
				bind:value={query}
				placeholder="Search title, author, series, ISBN or barcode"
				aria-label="Search the catalog"
			/>
			<select bind:value={kind} aria-label="Kind">
				<option value="">All kinds</option>
				<option value="book">Books</option>
				<option value="comic">Comics</option>
				<option value="other">Other</option>
			</select>
			<button onclick={() => ((creating = true), (selected = null), (notice = error = ''))}>
				New product
			</button>
		</div>
		<table>
			<thead>
				<tr>
					<th>ISBN / barcode</th><th>Title</th><th>Series #</th><th class="num">Price</th><th
						class="num"
					>
						Stock
					</th>
				</tr>
			</thead>
			<tbody>
				{#each rows as p (p.id)}
					<tr class="clickable" class:selected={selected?.id === p.id} onclick={() => select(p)}>
						<td class="code">{p.isbn ?? p.barcode ?? ''}</td>
						<td><span class="kind {p.kind}">{p.kind}</span>{p.title}</td>
						<td>{p.series ?? ''} {p.issue_number ?? ''}</td>
						<td class="num">{formatCents(p.price_cents)}</td>
						<td class="num" class:warn={p.stock_qty <= 0}>{p.stock_qty}</td>
					</tr>
				{:else}
					<tr><td colspan="5" class="empty">No products match.</td></tr>
				{/each}
			</tbody>
		</table>
	</section>

	<aside class="panel">
		{#if error}<p class="error" role="alert">{error}</p>{/if}
		{#if notice}<p class="ok" role="status">{notice}</p>{/if}
		{#if creating}
			<h2>New product</h2>
			<ProductForm withStock submitLabel="Add product" onsubmit={create} />
		{:else if selected}
			<h2><span>Edit</span><span class="muted">#{selected.id}</span></h2>
			<p class="panel-title">{selected.title}</p>
			{#key selected.id}
				<ProductForm initial={selected} submitLabel="Save" onsubmit={save} />
			{/key}

			<h2><span>Stock</span><span>{selected.stock_qty} in stock</span></h2>
			<form class="move" onsubmit={moveStock}>
				<select bind:value={reason} aria-label="Reason">
					<option value="purchase">Purchase (in)</option>
					<option value="return">Customer return (in)</option>
					<option value="loss">Loss / damaged (out)</option>
					<option value="adjustment">Count fix (+/-)</option>
				</select>
				<input class="num" bind:value={qty} placeholder="Qty" aria-label="Quantity" />
				<input bind:value={note} placeholder="Note" aria-label="Note" />
				<button>Apply</button>
			</form>
			<table>
				<thead>
					<tr><th>When</th><th>Reason</th><th class="num">Qty</th><th>Note</th></tr>
				</thead>
				<tbody>
					{#each movements as m (m.id)}
						<tr>
							<td>{localTime(m.created_at, true)}</td>
							<td>{m.reason}{m.sale_id ? ` #${m.sale_id}` : ''}</td>
							<td class="num">{m.qty_delta > 0 ? '+' : ''}{m.qty_delta}</td>
							<td>{m.note ?? ''}</td>
						</tr>
					{:else}
						<tr><td colspan="4" class="empty">No stock movements yet.</td></tr>
					{/each}
				</tbody>
			</table>
		{:else}
			<h2>Product</h2>
			<p class="muted">Pick a product to edit it or change its stock, or add a new one.</p>
		{/if}
	</aside>
</div>

<style>
	.layout {
		display: grid;
		grid-template-columns: minmax(0, 1fr) 420px;
		height: 100%;
	}
	.list {
		padding: 16px 20px;
		overflow: auto;
	}
	.filters {
		margin-bottom: 10px;
	}
	.filters input {
		flex: 1;
		min-width: 200px;
	}
	.panel {
		border-left: 2px solid var(--ink);
		padding: 16px 18px;
		overflow: auto;
	}
	.panel h2:first-of-type {
		margin-top: 0;
	}
	.panel-title {
		font-size: 18px;
		font-weight: 600;
		margin: 6px 0 10px;
	}
	.move {
		display: grid;
		grid-template-columns: 1fr 5em;
		gap: 6px;
		margin-bottom: 8px;
	}
	.move input.num {
		width: auto;
	}
	@media (max-width: 1180px) {
		.layout {
			grid-template-columns: minmax(0, 1fr) 360px;
		}
	}
</style>
