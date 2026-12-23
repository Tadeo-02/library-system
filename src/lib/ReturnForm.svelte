<script lang="ts">
	import { api, newRequestId, type Payment, type Product, type Sale } from '#lib/api.ts';
	import { addToCart, setQty, subtotal, type CartLine } from '#lib/cart.ts';
	import { paymentLabels } from '#lib/labels.ts';
	import { formatCents } from '#lib/money.ts';
	import ProductName from '#lib/ProductName.svelte';
	import { exchangeMethods, saleMethods } from '#lib/returns.ts';

	// Return some items of a sale (sales rules 12 and 13), or exchange them for others (rules 31 to 34). The app
	// works out the money.
	interface Props {
		sale: Sale;
		exchange?: boolean;
		/** `made`: the new sale of an exchange. */
		ondone: (made?: Sale) => void;
		oncancel: () => void;
	}
	let { sale, exchange = false, ondone, oncancel }: Props = $props();

	// svelte-ignore state_referenced_locally
	const lines = sale.items.filter((i) => i.returned_qty < i.qty);
	const left = lines.reduce((n, i) => n + i.qty - i.returned_qty, 0);
	/** Units to return, by line. With a single unit left there is nothing to choose. */
	let qty = $state<Record<number, number | null>>(
		Object.fromEntries(lines.map((i) => [i.id, left === 1 ? 1 : 0]))
	);
	/** Lines that came back damaged (rule 29). */
	let damaged = $state<Record<number, boolean>>({});
	// svelte-ignore state_referenced_locally
	const methods: Payment[] = exchange ? exchangeMethods(sale) : saleMethods(sale);
	let method = $state<Payment>(methods[0]);
	let amount = $state<number | null>(null);
	let error = $state('');
	let saving = $state(false);

	const request = $derived({
		sale_id: sale.id,
		items: lines
			.filter((i) => qty[i.id])
			.map((i) => ({ item_id: i.id, qty: qty[i.id] ?? 0, damaged: !!damaged[i.id] })),
		payment_method: method
	});

	const allDamaged = $derived(request.items.every((i) => i.damaged));
	const someDamaged = $derived(request.items.some((i) => i.damaged));

	// What the customer takes instead, at today's prices.
	let taken = $state<CartLine[]>([]);
	let search = $state('');
	let matches = $state.raw<Product[]>([]);
	let restMethod = $state<Payment>('cash');
	const restMethods: Payment[] = ['cash', 'card', 'transfer'];
	const newTotal = $derived(subtotal(taken));
	/** Above 0 the customer pays it; below 0 it goes back to them. */
	const difference = $derived(amount === null ? null : newTotal - amount);
	const swap = $derived({
		new_return: request,
		items: taken.map((l) => ({ product_id: l.product.id, qty: l.qty })),
		payment_method: difference !== null && difference > 0 ? restMethod : null,
		difference_cents: difference ?? 0
	});
	// Sent twice, the same exchange is saved once. A change makes a new one. By its text and
	// without the prices, so loading them again after an error keeps the id.
	const swapText = $derived(JSON.stringify([swap.new_return, swap.items, restMethod]));
	const requestId = $derived.by(() => {
		void swapText;
		return newRequestId();
	});

	function take(p: Product) {
		taken = addToCart(taken, p);
		search = '';
		matches = [];
		error = '';
	}

	// Like the sale screen: a code adds at once, text shows matches to pick from.
	async function lookup(e: SubmitEvent) {
		e.preventDefault();
		error = '';
		matches = [];
		if (!search.trim()) return;
		try {
			let hits = await api.findByCode(search);
			if (!hits.length) hits = (await api.searchProducts(search)).items;
			if (hits.length === 1) take(hits[0]);
			else if (hits.length) matches = hits;
			else error = `No hay resultados para "${search}"`;
		} catch (err) {
			error = String(err);
		}
	}

	let latest = 0;
	$effect(() => {
		const id = ++latest;
		amount = null;
		error = '';
		if (!request.items.length) return;
		api.previewReturn(request).then(
			(p) => {
				if (id === latest) amount = p.total_cents;
			},
			(e) => {
				if (id === latest) error = String(e);
			}
		);
	});

	/** Today's prices and stock again: another PC may have changed them. */
	async function refresh() {
		const now = await Promise.all(taken.map((l) => api.productDetail(l.product.id)));
		taken = taken.map((l) => ({ ...l, product: now.find((p) => p.id === l.product.id)! }));
	}

	async function save() {
		if (saving) return;
		saving = true;
		try {
			if (exchange) ondone(await api.createExchange({ ...swap, request_id: requestId }));
			else {
				await api.createReturn(request);
				ondone();
			}
		} catch (e) {
			error = String(e);
			if (exchange) await refresh().catch(() => {});
		} finally {
			saving = false;
		}
	}
</script>

<div class="return">
	{#if error}<p class="error" role="alert">{error}</p>{/if}
	{#each lines as i (i.id)}
		<div class="line">
			<label>
				<input
					type="number"
					min="0"
					max={i.qty - i.returned_qty}
					bind:value={qty[i.id]}
					aria-label="Unidades a devolver de {i.title}"
				/>
				<span>de {i.qty - i.returned_qty} × {i.title}</span>
			</label>
			<label>
				<input
					type="checkbox"
					bind:checked={damaged[i.id]}
					disabled={!qty[i.id]}
					aria-label="{i.title} está dañado"
				/>
				<span>Está dañado</span>
			</label>
		</div>
	{/each}
	{#if exchange}
		<form class="take" onsubmit={lookup}>
			<label>
				<span class="label">Se lleva</span>
				<input
					bind:value={search}
					placeholder="Código, ISBN o título y Enter"
					aria-label="Buscar el producto que se lleva"
				/>
			</label>
			<button class="secondary small">Agregar</button>
		</form>
		{#each matches as p (p.id)}
			<div class="line">
				<button class="secondary small" onclick={() => take(p)}>Elegir</button>
				<span>
					<ProductName product={p} />
					<span class="muted">{formatCents(p.price_cents)} · {p.stock_qty} en stock</span>
				</span>
			</div>
		{/each}
		{#each taken as l (l.product.id)}
			<label>
				<input
					type="number"
					min="0"
					value={l.qty}
					onchange={(e) => {
						taken = setQty(taken, l.product.id, Number(e.currentTarget.value));
						error = '';
					}}
					aria-label="Unidades que se lleva de {l.product.title}"
				/>
				<span>
					× <ProductName product={l.product} />
					<span class="muted">{formatCents(l.product.price_cents)}</span>
				</span>
			</label>
		{/each}
	{/if}
	<div class="foot">
		{#if methods.length > 1}
			<label>
				<span class="label">{exchange ? 'Lo que trae se pagó con' : 'Devolver por'}</span>
				<select bind:value={method}>
					{#each methods as m (m)}<option value={m}>{paymentLabels[m]}</option>{/each}
				</select>
			</label>
		{/if}
		<span>
			{#if amount === null}
				Elegir cuántas unidades vuelven.
			{:else if exchange && (difference === null || !taken.length)}
				Lo que trae vale <b>{formatCents(amount)}</b>. Buscar lo que se lleva.
			{:else if exchange && difference !== null}
				Trae {formatCents(amount)} y se lleva {formatCents(newTotal)}.
				{#if difference > 0}
					<b>Cobrar {formatCents(difference)}</b>
				{:else if difference < 0}
					<b>Devolver {formatCents(-difference)}</b> por {paymentLabels[method]}.
				{:else}
					<b>No hay diferencia.</b>
				{/if}
				{#if someDamaged}Lo dañado queda como pérdida.{/if}
			{:else}
				Devolver <b>{formatCents(amount)}</b> por {paymentLabels[method]}. {allDamaged
					? 'Lo dañado no vuelve al stock: queda como pérdida.'
					: someDamaged
						? 'Los productos vuelven al stock, menos lo dañado, que queda como pérdida.'
						: 'Los productos vuelven al stock.'}
				{#if method === 'web'}La plata se devuelve desde la web, no desde la caja.{/if}
			{/if}
		</span>
		{#if exchange && difference !== null && difference > 0 && taken.length}
			<label>
				<span class="label">Con</span>
				<select bind:value={restMethod} aria-label="Cómo paga la diferencia">
					{#each restMethods as m (m)}<option value={m}>{paymentLabels[m]}</option>{/each}
				</select>
			</label>
		{/if}
		<button
			class="danger small"
			disabled={amount === null || saving || (exchange && !taken.length)}
			onclick={save}
		>
			{exchange ? 'Cambiar' : 'Devolver'}
		</button>
		<button class="secondary small" onclick={oncancel}>Cancelar</button>
	</div>
</div>

<style>
	.return {
		display: grid;
		gap: 6px;
		padding: 6px 0;
	}
	label,
	.line,
	.foot {
		display: flex;
		align-items: center;
		gap: 10px;
	}
	.take {
		display: flex;
		gap: 10px;
	}
	.take input {
		width: 22em;
	}
	.line {
		gap: 24px;
	}
	input[type='number'] {
		width: 4.5em;
		min-height: 28px;
		padding: 2px 6px;
		text-align: right;
	}
</style>
