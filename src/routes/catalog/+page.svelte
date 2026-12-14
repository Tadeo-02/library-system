<script lang="ts">
	import {
		api,
		isSharedCodeError,
		type Movement,
		type Product,
		type ProductDetail,
		type ProductFields,
		type ProductOptions,
		type StockReason,
		localTime
	} from '#lib/api.ts';
	import { formatCents } from '#lib/money.ts';
	import { noFilters, seriesLabel, toFilter } from '#lib/product.ts';
	import ProductFilters from '#lib/ProductFilters.svelte';
	import ProductForm from '#lib/ProductForm.svelte';
	import ProductName from '#lib/ProductName.svelte';

	let choice = $state(noFilters());
	let options = $state<ProductOptions | null>(null);
	let rows = $state<Product[]>([]);
	let total = $state(0);
	let selected = $state<ProductDetail | null>(null);
	let creating = $state(false);
	let movements = $state<Movement[]>([]);
	let error = $state('');
	let notice = $state('');
	// Set when a save was refused because another product has the same code.
	let saveAnyway = $state<(() => void) | null>(null);

	let qty = $state('');
	let reason = $state<StockReason>('purchase');
	let note = $state('');

	let latest = 0;
	async function load() {
		const request = ++latest;
		try {
			const page = await api.searchProducts(choice.query, toFilter(choice));
			if (request !== latest) return; // a newer search is on its way
			rows = page.items;
			total = page.total;
		} catch (e) {
			error = String(e);
		}
	}

	async function loadOptions() {
		try {
			options = await api.productOptions();
		} catch (e) {
			error = String(e);
		}
	}
	loadOptions();

	$effect(() => {
		load();
	});

	function clearMessages() {
		notice = error = '';
		saveAnyway = null;
	}

	async function select(id: number) {
		clearMessages();
		try {
			const [detail, moves] = await Promise.all([api.productDetail(id), api.stockMovements(id)]);
			creating = false;
			selected = detail;
			movements = moves;
		} catch (e) {
			error = String(e);
		}
	}

	function saveFailed(e: unknown, retry: () => void) {
		error = String(e);
		saveAnyway = isSharedCodeError(e) ? retry : null;
	}

	async function save(fields: ProductFields) {
		if (!selected) return;
		const id = selected.id;
		clearMessages();
		try {
			await api.updateProduct(id, fields);
			selected = await api.productDetail(id);
			notice = 'Saved.';
			await Promise.all([load(), loadOptions()]);
		} catch (e) {
			saveFailed(e, () => save({ ...fields, allow_shared_code: true }));
		}
	}

	async function create(fields: ProductFields, initialStock: number) {
		clearMessages();
		try {
			const p = await api.createProduct({ ...fields, initial_stock: initialStock });
			await Promise.all([load(), loadOptions()]);
			await select(p.id);
			notice = `Added "${p.title}".`;
		} catch (e) {
			saveFailed(e, () => create({ ...fields, allow_shared_code: true }, initialStock));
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
			const p = await api.adjustStock(selected.id, delta, reason, note);
			selected = { ...selected, stock_qty: p.stock_qty };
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
		<ProductFilters bind:choice {options}>
			<button onclick={() => ((creating = true), (selected = null), clearMessages())}>
				New product
			</button>
		</ProductFilters>
		<p class="muted count" role="status">
			{total}
			{total === 1 ? 'product' : 'products'}{total > rows.length
				? `, first ${rows.length} shown. Search or filter to narrow it down.`
				: ''}
		</p>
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
					<tr class="clickable" class:selected={selected?.id === p.id} onclick={() => select(p.id)}>
						<td class="code">{p.isbn ?? p.barcode ?? ''}</td>
						<td><ProductName product={p} /></td>
						<td>{seriesLabel(p)}</td>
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
		{#if error}
			<div class="error" role="alert">
				{error}
				{#if saveAnyway}
					<p class="anyway">
						Right for variant covers and reprints. If not, check the code.
						<button class="secondary small" onclick={saveAnyway}>Save anyway</button>
					</p>
				{/if}
			</div>
		{/if}
		{#if notice}<p class="ok" role="status">{notice}</p>{/if}
		{#if creating}
			<h2>New product</h2>
			<ProductForm
				{options}
				submitLabel="Add product"
				onsubmit={create}
				onoptionschange={loadOptions}
			/>
		{:else if selected}
			<h2><span>Edit</span><span class="muted">#{selected.id}</span></h2>
			<p class="panel-title">{selected.title}</p>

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

			<h2>Details</h2>
			{#key selected.id}
				<ProductForm
					initial={selected}
					{options}
					submitLabel="Save"
					onsubmit={save}
					onoptionschange={loadOptions}
				/>
			{/key}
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
	.count {
		margin: 0 0 4px;
	}
	.anyway {
		margin: 6px 0 0;
		color: var(--ink);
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
