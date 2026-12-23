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
		dayStartUtc,
		localTime,
		today
	} from '#lib/api.ts';
	import { purchaseTotal, unitCost } from '#lib/cost.ts';
	import { count, reasonLabel } from '#lib/labels.ts';
	import { formatCents } from '#lib/money.ts';
	import { noFilters, parseSizes, seriesLabel, sizesNotice, toFilter } from '#lib/product.ts';
	import Categories from '#lib/Categories.svelte';
	import ProductFilters from '#lib/ProductFilters.svelte';
	import ProductForm from '#lib/ProductForm.svelte';
	import ProductName from '#lib/ProductName.svelte';

	let choice = $state(noFilters());
	// Only the inactive products, to bring one back (catalog rule 30).
	let showInactive = $state(false);
	let options = $state<ProductOptions | null>(null);
	let rows = $state<Product[]>([]);
	let total = $state(0);
	let selected = $state<ProductDetail | null>(null);
	let creating = $state(false);
	let editingCategories = $state(false);
	let movements = $state<Movement[]>([]);
	let error = $state('');
	let notice = $state('');
	// Set when a save was refused because another product has the same code.
	let saveAnyway = $state<(() => void) | null>(null);
	// Online mode: other PCs that haven't synced in 10 minutes may have sales not sent yet, so a count made
	// now can end up off (stock rule 14). It warns; it doesn't block.
	let stalePcs = $state<string[]>([]);
	// The product has stock: ask before making it inactive (catalog rule 28).
	let confirmInactive = $state<number | null>(null);

	let qty = $state('');
	let reason = $state<StockReason>('purchase');
	let note = $state('');
	// A purchase carries what it cost (stock rules 12 and 13), and maybe its real day if it was sold at a fair
	// (sales rule 18).
	let costMode = $state<'unit' | 'total'>('unit');
	let cost = $state('');
	let purchaseDay = $state('');
	const costQty = $derived(Math.abs(Math.trunc(Number(qty))));
	const costTotal = $derived(purchaseTotal(cost, costMode, costQty));

	// Other sizes of a merch item (catalog rules 16 to 21): "M, L, XL" and the initial stock of each.
	let sizesText = $state('');
	let sizeStock = $state<Record<string, number | null>>({});
	const newSizes = $derived(parseSizes(sizesText));

	let latest = 0;
	async function load() {
		const request = ++latest;
		try {
			const page = await api.searchProducts(choice.query, {
				...toFilter(choice),
				inactive: showInactive
			});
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
		confirmInactive = null;
	}

	/** Show the form of a new product, or the merch categories, in the panel. */
	function open(panel: 'product' | 'categories') {
		creating = panel === 'product';
		editingCategories = panel === 'categories';
		selected = null;
		clearMessages();
	}

	async function select(id: number) {
		clearMessages();
		try {
			const [detail, moves] = await Promise.all([api.productDetail(id), api.stockMovements(id)]);
			creating = editingCategories = false;
			if (selected?.id !== id) {
				sizesText = '';
				sizeStock = {};
			}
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
			notice = 'Guardado.';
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
			notice = p.reactivated
				? `Se reactivó "${p.title}" (${p.variant}), que estaba desactivado: código interno ${p.sku}, ${p.stock_qty} en stock.`
				: `Se agregó "${p.title}".`;
		} catch (e) {
			saveFailed(e, () => create({ ...fields, allow_shared_code: true }, initialStock));
		}
	}

	async function addSizes(e: SubmitEvent) {
		e.preventDefault();
		if (!selected) return;
		clearMessages();
		if (!newSizes.length) {
			error = 'Escribir los talles, separados por comas';
			return;
		}
		const stocks = newSizes.map((v) => Math.trunc(Number(sizeStock[v] || 0)));
		if (stocks.some((n) => !Number.isFinite(n) || n < 0)) {
			error = 'El stock de cada talle tiene que ser 0 o más';
			return;
		}
		try {
			const added = await api.addSizes(
				selected.id,
				newSizes.map((variant, i) => ({ variant, initial_stock: stocks[i] }))
			);
			sizesText = '';
			sizeStock = {};
			await load();
			notice = sizesNotice(added);
		} catch (err) {
			error = String(err);
		}
	}

	/** Make the product inactive, or active again. One with stock asks first, with the count of this moment. */
	async function setActive(active: boolean, anyway = false) {
		if (!selected) return;
		const id = selected.id;
		clearMessages();
		try {
			if (!active && !anyway) {
				const { stock_qty } = await api.productDetail(id);
				if (selected?.id !== id) return;
				selected = { ...selected, stock_qty };
				if (stock_qty > 0) {
					confirmInactive = id;
					return;
				}
			}
			const p = await api.setProductActive(id, active);
			if (selected?.id === id) selected = { ...selected, active: p.active };
			await Promise.all([load(), loadOptions()]);
			notice = active ? `Se reactivó "${p.title}".` : `Se desactivó "${p.title}".`;
		} catch (e) {
			error = String(e);
		}
	}

	async function moveStock(e: SubmitEvent | null, anyway = false) {
		e?.preventDefault();
		if (!selected) return;
		const n = Math.abs(Math.trunc(Number(qty)));
		if (!n) {
			error = 'Escribir una cantidad';
			return;
		}
		stalePcs = [];
		if (!anyway) {
			const status = await api.connectionStatus().catch(() => null);
			const stale = status?.online ? status.others.filter((o) => o.stale) : [];
			if (stale.length) {
				stalePcs = stale.map((o) => o.name);
				return;
			}
		}
		const purchase = reason === 'purchase';
		if (purchase && costTotal === null) {
			error = 'Escribir cuánto costó la compra, por unidad o en total.';
			return;
		}
		if (purchase && purchaseDay > today()) {
			error = 'La fecha de la compra no puede ser un día que todavía no llegó.';
			return;
		}
		// Losses remove stock; adjustments use the sign typed.
		const delta = reason === 'loss' ? -n : reason === 'adjustment' ? Math.trunc(Number(qty)) : n;
		try {
			const p = await api.adjustStock(
				selected.id,
				delta,
				reason,
				note,
				purchase ? (costTotal ?? undefined) : undefined,
				purchase && purchaseDay ? dayStartUtc(purchaseDay) : undefined
			);
			selected = { ...selected, stock_qty: p.stock_qty };
			movements = await api.stockMovements(selected.id);
			qty = note = cost = purchaseDay = '';
			notice = 'Stock actualizado.';
			error = '';
			await load();
		} catch (err) {
			error = String(err);
		}
	}
</script>

<div class="layout">
	<section class="list">
		<h1>Catálogo</h1>
		<ProductFilters bind:choice {options}>
			<button onclick={() => open('product')}>Producto nuevo</button>
			<button class="secondary" onclick={() => open('categories')}>Categorías</button>
		</ProductFilters>
		<label class="inactive">
			<input type="checkbox" bind:checked={showInactive} />
			Ver desactivados
		</label>
		<p class="muted count" role="status">
			{showInactive
				? count(total, 'producto desactivado', 'productos desactivados')
				: count(total, 'producto', 'productos')}{total > rows.length
				? `, se muestran los primeros ${rows.length}. Buscar o filtrar para ver menos.`
				: ''}
		</p>
		<table>
			<thead>
				<tr>
					<th>ISBN / código</th><th>Título</th><th>Serie</th><th class="num">Precio</th><th
						class="num"
					>
						Stock
					</th>
				</tr>
			</thead>
			<tbody>
				{#each rows as p (p.id)}
					<tr class="clickable" class:selected={selected?.id === p.id} onclick={() => select(p.id)}>
						<td class="code">{p.isbn ?? p.barcode ?? p.sku ?? ''}</td>
						<td><ProductName product={p} /></td>
						<td>{seriesLabel(p)}</td>
						<td class="num">{formatCents(p.price_cents)}</td>
						<td class="num" class:warn={p.stock_qty <= 0}>{p.stock_qty}</td>
					</tr>
				{:else}
					<tr><td colspan="5" class="empty">Ningún producto coincide.</td></tr>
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
						Es normal en tapas variantes y reimpresiones. Si no, revisar el código.
						<button class="secondary small" onclick={saveAnyway}>Guardar igual</button>
					</p>
				{/if}
			</div>
		{/if}
		{#if notice}<p class="ok" role="status">{notice}</p>{/if}
		{#if stalePcs.length}
			<p class="error" role="alert">
				{stalePcs.join(', ')} no se sincroniza hace más de 10 minutos: puede tener ventas sin enviar,
				y este cambio de stock puede quedar corrido por esas ventas.
				<button class="danger small" onclick={() => moveStock(null, true)}>Cambiar igual</button>
				<button class="secondary small" onclick={() => (stalePcs = [])}>No</button>
			</p>
		{/if}
		{#if selected && confirmInactive === selected.id}
			<p class="error" role="alert">
				"{selected.title}" tiene {count(selected.stock_qty, 'unidad', 'unidades')} en stock. Si se desactiva,
				no aparece más para vender. El stock no cambia.
				<button class="danger small" onclick={() => setActive(false, true)}>
					Desactivar igual
				</button>
				<button class="secondary small" onclick={() => (confirmInactive = null)}>No</button>
			</p>
		{/if}
		{#if creating}
			<h2>Producto nuevo</h2>
			<ProductForm
				{options}
				submitLabel="Agregar producto"
				onsubmit={create}
				onoptionschange={loadOptions}
			/>
		{:else if editingCategories}
			<Categories {options} onchange={loadOptions} />
		{:else if selected}
			<h2><span>Editar</span><span class="muted">#{selected.id}</span></h2>
			<p class="panel-title">{selected.title}</p>
			<p class="state">
				{#if !selected.active}
					<span>Desactivado: no aparece para vender.</span>
				{/if}
				<button class="secondary small" onclick={() => setActive(!selected?.active)}>
					{selected.active ? 'Desactivar' : 'Reactivar'}
				</button>
			</p>

			<h2><span>Stock</span><span>{selected.stock_qty} en stock</span></h2>
			<form class="move" onsubmit={moveStock}>
				<select bind:value={reason} aria-label="Motivo">
					<option value="purchase">Compra (entra)</option>
					<option value="return">Devolución (entra)</option>
					<option value="loss">Pérdida o daño (sale)</option>
					<option value="adjustment">Ajuste de conteo (+/-)</option>
				</select>
				<input class="num" bind:value={qty} placeholder="Cant." aria-label="Cantidad" />
				<input bind:value={note} placeholder="Nota" aria-label="Nota" />
				<button>Aplicar</button>
				{#if reason === 'purchase'}
					<div class="cost">
						<select bind:value={costMode} aria-label="Cómo se escribe el costo">
							<option value="unit">Costo por unidad</option>
							<option value="total">Costo total</option>
						</select>
						<input class="num" bind:value={cost} placeholder="$" aria-label="Costo" />
						<span class="muted">
							{#if costTotal !== null && costQty > 0}
								{costMode === 'unit'
									? `Total ${formatCents(costTotal)}`
									: `${formatCents(unitCost(costTotal, costQty))} c/u`}
							{/if}
						</span>
						<label class="day">
							<span class="label">Fecha real (si se vendió en una feria)</span>
							<input type="date" bind:value={purchaseDay} max={today()} />
						</label>
					</div>
				{/if}
			</form>
			<table>
				<thead>
					<tr><th>Fecha</th><th>Motivo</th><th class="num">Cant.</th><th>Nota</th></tr>
				</thead>
				<tbody>
					{#each movements as m (m.id)}
						<tr>
							<td>{localTime(m.created_at, true)}</td>
							<td>{reasonLabel(m.reason)}{m.sale_id ? ` #${m.sale_id}` : ''}</td>
							<td class="num">{m.qty_delta > 0 ? '+' : ''}{m.qty_delta}</td>
							<td>
								{m.note ?? ''}
								{#if m.cost_cents !== null}
									<span class="muted">
										{m.note ? '·' : ''} Costo {formatCents(m.cost_cents)}
										({formatCents(unitCost(m.cost_cents, m.qty_delta))} c/u)
									</span>
								{/if}
							</td>
						</tr>
					{:else}
						<tr><td colspan="4" class="empty">Todavía no hay movimientos de stock.</td></tr>
					{/each}
				</tbody>
			</table>

			{#if selected.kind === 'other'}
				<h2>Talles</h2>
				{#if selected.variant}
					<form class="sizes" onsubmit={addSizes}>
						<label>
							<span class="label">Talles nuevos</span>
							<input bind:value={sizesText} placeholder="M, L, XL" />
						</label>
						{#each newSizes as size, i (i)}
							<label>
								<span class="label">Stock {size}</span>
								<input
									class="num"
									type="number"
									min="0"
									placeholder="0"
									bind:value={sizeStock[size]}
								/>
							</label>
						{/each}
						<p class="muted">
							Cada talle es un producto nuevo, con su código interno. Copia título, precio, costo y
							etiquetas de este ({selected.variant}).
						</p>
						<div><button>Agregar talles</button></div>
					</form>
				{:else}
					<p class="muted">
						Para agregar talles, primero escribir el talle de este artículo en Variante y guardar.
					</p>
				{/if}
			{/if}

			<h2>Datos</h2>
			{#key selected.id}
				<ProductForm
					initial={selected}
					{options}
					submitLabel="Guardar"
					onsubmit={save}
					onoptionschange={loadOptions}
				/>
			{/key}
		{:else}
			<h2>Producto</h2>
			<p class="muted">Elegir un producto para editarlo o cambiar su stock, o agregar uno nuevo.</p>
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
	.state {
		display: flex;
		align-items: center;
		gap: 8px;
		margin: 0 0 10px;
	}
	.inactive {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		margin-bottom: 6px;
	}
	.move {
		display: grid;
		grid-template-columns: minmax(0, 1fr) 6.5em;
		gap: 6px;
		margin-bottom: 8px;
	}
	.cost {
		grid-column: 1 / -1;
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 6px;
	}
	.cost input.num {
		width: 8em;
	}
	.cost .day {
		display: flex;
		align-items: center;
		gap: 6px;
	}
	.sizes {
		display: grid;
		gap: 6px;
	}
	.sizes label {
		display: grid;
		grid-template-columns: 8em minmax(0, 1fr);
		align-items: center;
	}
	.sizes p {
		margin: 0;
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
