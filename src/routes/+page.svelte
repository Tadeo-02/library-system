<script lang="ts">
	import { api, type Payment, type Product, type Sale } from '#lib/api.ts';
	import { addToCart, setQty, shortLines, subtotal, type CartLine } from '#lib/cart.ts';
	import { formatCents, parseCents } from '#lib/money.ts';

	let input = $state('');
	let matches = $state<Product[]>([]);
	let cart = $state<CartLine[]>([]);
	let discount = $state('');
	let payment = $state<Payment>('cash');
	let error = $state('');
	let lastSale = $state<Sale | null>(null);
	let scanBox: HTMLInputElement;

	const sub = $derived(subtotal(cart));
	const discountCents = $derived(discount.trim() ? parseCents(discount) : 0);
	const total = $derived(sub - (discountCents ?? 0));
	const short = $derived(shortLines(cart));

	function add(p: Product) {
		cart = addToCart(cart, p);
		input = '';
		matches = [];
		error = '';
		scanBox.focus();
	}

	// Enter: a scanned code adds at once; text shows matches to pick from.
	async function lookup(e: SubmitEvent) {
		e.preventDefault();
		error = '';
		if (!input.trim()) return;
		try {
			const hit = await api.findByCode(input);
			if (hit) return add(hit);
			matches = await api.searchProducts(input);
			if (matches.length === 1) add(matches[0]);
			else if (matches.length === 0) error = `Nothing found for "${input}"`;
		} catch (err) {
			error = String(err);
		}
	}

	async function complete() {
		error = '';
		if (discountCents === null) {
			error = 'Discount is not a valid amount';
			return;
		}
		try {
			lastSale = await api.createSale({
				items: cart.map((l) => ({ product_id: l.product.id, qty: l.qty })),
				payment_method: payment,
				discount_cents: discountCents
			});
			cart = [];
			discount = '';
			payment = 'cash';
			scanBox.focus();
		} catch (err) {
			error = String(err);
		}
	}

	function onkeydown(e: KeyboardEvent) {
		if (e.key === 'F12' && cart.length) {
			e.preventDefault();
			complete();
		}
	}
</script>

<svelte:window {onkeydown} />

<h1>Sale</h1>
{#if error}<p class="error" role="alert">{error}</p>{/if}
{#if lastSale}
	<p class="ok">
		Sale #{lastSale.id} saved: {formatCents(lastSale.total_cents)} ({lastSale.payment_method}).
	</p>
{/if}

<form class="row" onsubmit={lookup}>
	<!-- svelte-ignore a11y_autofocus -->
	<input
		bind:this={scanBox}
		bind:value={input}
		placeholder="Scan barcode / ISBN or type a title, then Enter"
		style="flex: 1"
		autofocus
	/>
	<button>Add</button>
</form>

{#if matches.length > 1}
	<table>
		<thead>
			<tr>
				<th>Pick one</th><th>Series #</th><th class="num">Price</th><th class="num">Stock</th>
			</tr>
		</thead>
		<tbody>
			{#each matches as p (p.id)}
				<tr class="clickable" onclick={() => add(p)}>
					<td>{p.title}</td>
					<td>{p.series ?? ''} {p.issue_number ?? ''}</td>
					<td class="num">{formatCents(p.price_cents)}</td>
					<td class="num">{p.stock_qty}</td>
				</tr>
			{/each}
		</tbody>
	</table>
{/if}

<h2>Cart</h2>
<table>
	<thead>
		<tr>
			<th>Item</th><th class="num">Unit</th><th class="num">Qty</th><th class="num">Total</th><th
			></th>
		</tr>
	</thead>
	<tbody>
		{#each cart as l (l.product.id)}
			<tr>
				<td>
					{l.product.title}
					{#if l.qty > l.product.stock_qty}<span class="error-text">
							(only {l.product.stock_qty} in stock)
						</span>{/if}
				</td>
				<td class="num">{formatCents(l.product.price_cents)}</td>
				<td class="num">
					<input
						class="num"
						type="number"
						min="0"
						value={l.qty}
						onchange={(e) => (cart = setQty(cart, l.product.id, Number(e.currentTarget.value)))}
						aria-label="Quantity"
					/>
				</td>
				<td class="num">{formatCents(l.product.price_cents * l.qty)}</td>
				<td>
					<button class="secondary" onclick={() => (cart = setQty(cart, l.product.id, 0))}>
						Remove
					</button>
				</td>
			</tr>
		{:else}
			<tr><td colspan="5" class="muted">Empty. Scan or search to add items.</td></tr>
		{/each}
	</tbody>
</table>

<div class="totals">
	<span>Subtotal <b>{formatCents(sub)}</b></span>
	<label>Discount <input class="num" bind:value={discount} placeholder="0.00" /></label>
	<label>
		Payment
		<select bind:value={payment}>
			<option value="cash">Cash</option>
			<option value="card">Card</option>
			<option value="transfer">Transfer</option>
			<option value="other">Other</option>
		</select>
	</label>
	<span class="total">Total {formatCents(Math.max(total, 0))}</span>
	<button disabled={!cart.length || short.length > 0} onclick={complete}>
		Complete sale <kbd>F12</kbd>
	</button>
</div>

<style>
	.totals {
		display: flex;
		flex-wrap: wrap;
		gap: 16px;
		align-items: center;
		justify-content: flex-end;
		margin-top: 8px;
		padding: 8px;
		background: var(--panel);
		border: 1px solid var(--line);
	}
	.total {
		font-size: 18px;
		font-weight: 700;
	}
	.error-text {
		color: var(--danger);
	}
	h2 {
		margin-top: 12px;
	}
</style>
