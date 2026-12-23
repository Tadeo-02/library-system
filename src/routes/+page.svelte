<script lang="ts">
	import { tick } from 'svelte';
	import {
		api,
		dayStartUtc,
		isShortStockError,
		newRequestId,
		SHORT_STOCK,
		today,
		type NewSaleItem,
		type Payment,
		type Product,
		type Sale
	} from '#lib/api.ts';
	import { session } from '#lib/session.svelte.ts';
	import {
		addToCart,
		discountCents as toCents,
		fitSaleDiscount,
		lineDiscount,
		lineTotal,
		setDiscount,
		setDiscountUnit,
		setQty,
		shortLines,
		subtotal,
		type CartLine,
		type DiscountUnit
	} from '#lib/cart.ts';
	import { count, kindLabels, paymentLabels, paymentText } from '#lib/labels.ts';
	import { formatCents } from '#lib/money.ts';
	import { otherMethod, splitPayment } from '#lib/payment.ts';
	import { editionLabel, seriesLabel } from '#lib/product.ts';
	import ProductName from '#lib/ProductName.svelte';

	let input = $state('');
	let matches = $state<Product[]>([]);
	let matchNote = $state('');
	let cart = $state<CartLine[]>([]);
	let discount = $state('');
	let discountUnit = $state<DiscountUnit>('percent');
	let payment = $state<Payment>('cash');
	// A second method, only when the clerk splits the payment (sales rule 10).
	let second = $state<Payment | null>(null);
	let splitTyped = $state('');
	let splitBox = $state<HTMLInputElement>();
	let error = $state('');
	let lastSale = $state<Sale | null>(null);
	let last = $state<Product | null>(null);
	let scanBox: HTMLInputElement;
	// Online mode: stock shown is the PC's copy less its queue, and a sale may take more than that once the
	// clerk confirms (sales rule 14). Local mode never sells past the stock (rule 3).
	let online = $state(false);
	let askShort = $state(false);
	api
		.connectionStatus()
		.then((s) => (online = s.online))
		.catch(() => {});

	// `web` is only for a preorder picked up, never picked by hand (sales rule 25), and `other` only stays on old
	// sales (rule 28).
	const methods = (Object.entries(paymentLabels) as [Payment, string][]).filter(
		([m]) => m !== 'web' && m !== 'other'
	);

	// A fair sale, loaded later from its sheet (sales rules 17 to 21): it counts on the fair's day and takes
	// that day's prices. The mode stays on for the next sale, to load a whole sheet.
	let fair = $state(false);
	let fairDay = $state('');
	// A preorder paid on the website, picked up now (sales rules 24 and 25): it counts today, takes the prices
	// of the payment day and is paid with `web` only. It is one customer: the mode goes off after the sale.
	let pickup = $state(false);
	let paidDay = $state('');
	/** The day whose prices the sale takes, if not today's. */
	const priceDay = $derived(fair ? fairDay : pickup ? paidDay : '');
	/** The prices of `day`, for the screen. Only an answer for the day shown now is kept. */
	let dayPrices = $state.raw<{ day: string; prices: Record<number, number> }>({
		day: '',
		prices: {}
	});
	$effect(() => {
		const ids = cart.map((l) => l.product.id);
		const day = priceDay;
		if (!day || !ids.length) return;
		api
			.pricesOnDay(dayStartUtc(day), ids)
			.then((list) => {
				if (day !== priceDay) return;
				dayPrices = {
					day,
					prices: Object.fromEntries(list.map((p) => [p.product_id, p.price_cents]))
				};
			})
			.catch((e) => {
				if (day === priceDay) error = String(e);
			});
	});
	/** Every line has its price of that day: until then the total isn't the one the sale will take. */
	const pricesReady = $derived(
		(!fair && !pickup) ||
			(!!priceDay &&
				dayPrices.day === priceDay &&
				cart.every((l) => dayPrices.prices[l.product.id] !== undefined))
	);
	/** The cart with the prices the sale will take. */
	const priced = $derived(
		(fair || pickup) && pricesReady
			? cart.map((l) => ({
					...l,
					product: { ...l.product, price_cents: dayPrices.prices[l.product.id] }
				}))
			: cart
	);

	const sub = $derived(subtotal(priced));
	const discountCents = $derived.by(() => {
		const cents = toCents(discount, discountUnit, sub);
		return cents !== null && discountUnit === 'percent' ? fitSaleDiscount(priced, cents) : cents;
	});
	const total = $derived(sub - (discountCents ?? 0));
	const split = $derived(second && splitPayment(payment, second, splitTyped, total));
	const short = $derived(shortLines(cart));
	// One id per sale attempt: sending the same sale again (F12 pressed twice) reuses the id, and the
	// sale is saved once. A change to the cart, discount or payment makes a new sale with a new id.
	const requestId = $derived.by(() => {
		void JSON.stringify([
			cart,
			discount,
			discountUnit,
			payment,
			second,
			splitTyped,
			fair,
			fairDay,
			pickup,
			paidDay
		]);
		return newRequestId();
	});
	// An emptied cart is a sale given up: the next one starts without discount and in % (rule 30).
	$effect(() => {
		if (cart.length) return;
		discount = '';
		discountUnit = 'percent';
	});
	// A change to the sale is a new sale: the question goes away.
	$effect(() => {
		void JSON.stringify([
			cart,
			discount,
			discountUnit,
			payment,
			second,
			splitTyped,
			pickup,
			paidDay
		]);
		askShort = false;
	});

	function add(p: Product) {
		cart = addToCart(cart, p);
		last = p;
		lastSale = null;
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
			const hits = await api.findByCode(input);
			if (hits.length === 1) return add(hits[0]);
			if (hits.length > 1) {
				// Variant covers and reprints can share a code: the seller picks.
				matches = hits;
				matchNote = `${hits.length} productos comparten este código`;
				return;
			}
			const page = await api.searchProducts(input);
			matches = page.items;
			matchNote =
				page.total > page.items.length
					? `primeros ${page.items.length} de ${count(page.total, 'resultado', 'resultados')}`
					: count(page.total, 'resultado', 'resultados');
			if (matches.length === 1) add(matches[0]);
			else if (matches.length === 0) error = `No hay resultados para "${input}"`;
		} catch (err) {
			error = String(err);
		}
	}

	async function openSplit() {
		second = otherMethod(payment);
		await tick();
		splitBox?.focus();
	}

	function closeSplit() {
		second = null;
		splitTyped = '';
	}

	/** The first method changed to the one picked as second: they must differ. */
	function keepMethodsApart() {
		if (second === payment) second = otherMethod(payment);
	}

	function discountError(what: string, unit: DiscountUnit) {
		return unit === 'percent'
			? `${what} tiene que ser un porcentaje de 0 a 100. Para descontar pesos, elegir $.`
			: `${what} no es un monto válido`;
	}

	async function complete(allowShort = false) {
		error = '';
		askShort = false;
		if (discountCents === null) {
			error = discountError('El descuento de la venta', discountUnit);
			return;
		}
		const items: NewSaleItem[] = [];
		// With the prices of the sale's day: a percentage is of what the sale will charge.
		for (const l of priced) {
			const discount_cents = lineDiscount(l);
			if (discount_cents === null) {
				error = discountError(`El descuento de "${l.product.title}"`, l.discountUnit ?? 'percent');
				return;
			}
			items.push({ product_id: l.product.id, qty: l.qty, discount_cents });
		}
		if (split && !split.second) {
			error = `Escribir cuánto se paga con ${paymentLabels[split.typedMethod]}: más de $ 0 y menos que el total.`;
			return;
		}
		const second_payment = split?.second ?? null;
		if (fair && (!fairDay || fairDay > today())) {
			error = 'Elegir el día de la feria: hoy o un día anterior.';
			return;
		}
		if (pickup && (!paidDay || paidDay > today())) {
			error = 'Elegir el día en que el cliente pagó en la web: hoy o un día anterior.';
			return;
		}
		try {
			lastSale = fair
				? await api.createLateSale({
						day_start: dayStartUtc(fairDay),
						items,
						payment_method: payment,
						second_payment,
						discount_cents: discountCents,
						request_id: requestId
					})
				: await api.createSale(
						pickup
							? {
									items,
									payment_method: 'web',
									second_payment: null,
									discount_cents: discountCents,
									request_id: requestId,
									paid_day_start: dayStartUtc(paidDay)
								}
							: {
									items,
									payment_method: payment,
									second_payment,
									discount_cents: discountCents,
									request_id: requestId
								},
						allowShort
					);
			cart = [];
			last = null;
			discount = '';
			discountUnit = 'percent';
			payment = 'cash';
			closeSplit();
			pickup = false;
			paidDay = '';
			scanBox.focus();
		} catch (err) {
			if (isShortStockError(err)) askShort = true;
			else error = String(err);
		}
	}

	function onkeydown(e: KeyboardEvent) {
		// Hidden under the lock screen: the cart waits as it is (access rule 5).
		if (session.locked) return;
		if (e.key === 'F12' && cart.length && pricesReady) {
			e.preventDefault();
			complete(askShort);
		} else if (e.key === 'Escape' && askShort) {
			askShort = false;
			scanBox.focus();
		}
	}
</script>

<svelte:window {onkeydown} />

<h1 class="visually-hidden">Vender</h1>

<div class="sale">
	<section class="work">
		<form class="scan" onsubmit={lookup}>
			<label for="scan" class="scan-label">Escanear</label>
			<!-- svelte-ignore a11y_autofocus -->
			<input
				id="scan"
				bind:this={scanBox}
				bind:value={input}
				placeholder="Código de barras, ISBN o código interno, o escribir un título y Enter"
				autocomplete="off"
				autofocus
			/>
			<button class="secondary">Agregar</button>
		</form>

		{#if error}<p class="error" role="alert">{error}</p>{/if}
		{#if askShort}
			<p class="error ask" role="alert">
				{SHORT_STOCK}
				<button class="danger small" onclick={() => complete(true)}>
					Sí, vender igual <kbd>F12</kbd>
				</button>
				<button class="secondary small" onclick={() => (askShort = false)}>
					No <kbd>Esc</kbd>
				</button>
			</p>
		{/if}
		{#if lastSale}
			<p class="ok" role="status">
				{lastSale.pending
					? 'Venta guardada, por enviar'
					: lastSale.payment_method === 'web'
						? `Retiro de preventa #${lastSale.id} guardado`
						: `${fair ? 'Venta de feria' : 'Venta'} #${lastSale.id} guardada`}:
				{formatCents(lastSale.total_cents)} ({paymentText(lastSale)}).
			</p>
		{/if}

		{#if matches.length > 1}
			<h2><span>Elegir uno</span><span class="muted">{matchNote}</span></h2>
			<table>
				<thead>
					<tr>
						<th>Título</th><th>Serie</th><th class="num">Stock</th><th class="num">Precio</th>
					</tr>
				</thead>
				<tbody>
					{#each matches as p (p.id)}
						<tr class="clickable" onclick={() => add(p)}>
							<td><ProductName product={p} /></td>
							<td>{seriesLabel(p)}</td>
							<td class="num">{p.stock_qty}</td>
							<td class="num">{formatCents(p.price_cents)}</td>
						</tr>
					{/each}
				</tbody>
			</table>
		{/if}

		<div class="stage" aria-live="polite">
			{#if last}
				<div class="stage-meta">
					<span class="label">Último producto</span>
					<span class="stage-code">{last.isbn ?? last.barcode ?? last.sku ?? ''}</span>
				</div>
				<div class="stage-title">
					<strong>{last.title}</strong>
					<span class="muted">
						<span class="kind {last.kind}">{kindLabels[last.kind]}</span>
						{[last.authors, seriesLabel(last), editionLabel(last)].filter(Boolean).join(' · ')}
					</span>
				</div>
				<div class="stage-price">{formatCents(last.price_cents)}</div>
			{:else}
				<div class="stage-meta"><span class="label">Último producto</span></div>
				<div class="stage-title stage-empty">Escanear un producto para empezar la venta.</div>
			{/if}
		</div>

		<h2>
			<span>Carrito · {count(cart.length, 'producto', 'productos')}</span>
			<span>
				{count(
					cart.reduce((n, l) => n + l.qty, 0),
					'unidad',
					'unidades'
				)}
			</span>
		</h2>
		<table class="cart">
			<thead>
				<tr>
					<th>Código</th><th>Producto</th><th class="num">Stock</th><th class="num">Precio</th><th
						class="num"
					>
						Cant.
					</th><th class="num">Desc.</th><th class="num">Total</th><th></th>
				</tr>
			</thead>
			<tbody>
				{#each priced as l (l.product.id)}
					<tr class:selected={last?.id === l.product.id}>
						<td class="code">{l.product.isbn ?? l.product.barcode ?? l.product.sku ?? ''}</td>
						<td>
							<ProductName product={l.product} />
							{#if l.qty > l.product.stock_qty}
								<span class="warn">· solo hay {l.product.stock_qty}</span>
							{/if}
						</td>
						<td class="num" class:warn={l.qty > l.product.stock_qty}>{l.product.stock_qty}</td>
						<td class="num">{formatCents(l.product.price_cents)}</td>
						<td class="num">
							<input
								class="qty"
								type="number"
								min="0"
								value={l.qty}
								onchange={(e) => (cart = setQty(cart, l.product.id, Number(e.currentTarget.value)))}
								aria-label="Cantidad de {l.product.title}"
							/>
						</td>
						<td class="num nowrap">
							<input
								class="line-discount num"
								value={l.discount ?? ''}
								oninput={(e) => (cart = setDiscount(cart, l.product.id, e.currentTarget.value))}
								onkeydown={(e) => {
									if (e.key === 'Enter') scanBox.focus();
								}}
								placeholder="0"
								aria-label="Descuento de {l.product.title}"
							/>
							<select
								class="unit"
								value={l.discountUnit ?? 'percent'}
								onchange={(e) =>
									(cart = setDiscountUnit(
										cart,
										l.product.id,
										e.currentTarget.value as DiscountUnit
									))}
								aria-label="Descuento de {l.product.title} en porcentaje o en pesos"
							>
								<option value="percent">%</option>
								<option value="amount">$</option>
							</select>
						</td>
						<td class="num">{formatCents(Math.max(lineTotal(l), 0))}</td>
						<td class="num">
							<button
								class="secondary small"
								onclick={() => (cart = setQty(cart, l.product.id, 0))}
							>
								Quitar
							</button>
						</td>
					</tr>
				{:else}
					<tr>
						<td colspan="8" class="empty">Vacío. Escanear o buscar para agregar productos.</td>
					</tr>
				{/each}
			</tbody>
		</table>
		{#if short.length}
			<p class="warn short">
				No alcanza el stock de {short.map((l) => l.product.title).join(', ')}.
				{fair
					? 'Al cargar la venta de feria, la app agrega lo que falta con un ajuste automático.'
					: online
						? 'Si el producto está en la mano, se puede vender igual.'
						: 'Bajar la cantidad para completar la venta.'}
			</p>
		{/if}
	</section>

	<aside class="pay">
		<div class="block fair" class:on={fair}>
			<label>
				<input type="checkbox" bind:checked={fair} onchange={() => fair && (pickup = false)} />
				<span class="label">Venta de feria</span>
			</label>
			{#if fair}
				<label class="line">
					<span class="label">Día de la feria</span>
					<input type="date" bind:value={fairDay} max={today()} />
				</label>
				<p class="muted">
					{fairDay
						? 'Cuenta en ese día y lleva los precios que había al empezar ese día.'
						: 'Elegir el día de la feria para ver sus precios.'}
				</p>
			{/if}
		</div>
		<div class="block fair" class:on={pickup}>
			<label>
				<input
					type="checkbox"
					bind:checked={pickup}
					onchange={() => {
						if (pickup) {
							fair = false;
							closeSplit();
						}
					}}
				/>
				<span class="label">Retiro de preventa (pagada en la web)</span>
			</label>
			{#if pickup}
				<label class="line">
					<span class="label">Día del pago en la web</span>
					<input type="date" bind:value={paidDay} max={today()} />
				</label>
				<p class="muted">
					{paidDay
						? 'Cuenta hoy y lleva los precios que había al empezar el día del pago.'
						: 'Elegir el día en que el cliente pagó para ver sus precios.'}
				</p>
			{/if}
		</div>
		<div class="block">
			<div class="line">
				<span class="label">Subtotal</span><span class="sub">{formatCents(sub)}</span>
			</div>
			<div class="line">
				<label class="label" for="discount">Descuento de la venta</label>
				<span class="nowrap">
					<input id="discount" class="num" bind:value={discount} placeholder="0" />
					<select
						class="unit"
						bind:value={discountUnit}
						aria-label="Descuento de la venta en porcentaje o en pesos"
					>
						<option value="percent">%</option>
						<option value="amount">$</option>
					</select>
				</span>
			</div>
			{#if discountUnit === 'percent' && discountCents}
				<div class="line">
					<span class="label">Se descuentan</span><span>{formatCents(discountCents)}</span>
				</div>
			{/if}
		</div>
		{#if pickup}
			<div class="block">
				<span class="label">Medio de pago</span>
				<p class="web">Web (ya pagado). No es plata de la caja.</p>
			</div>
		{:else}
			<fieldset class="block">
				<legend class="label">Medio de pago</legend>
				<div class="methods">
					{#each methods as [value, label] (value)}
						<label class:on={payment === value}>
							<input
								type="radio"
								name="payment"
								{value}
								bind:group={payment}
								onchange={keepMethodsApart}
							/>
							{label}
						</label>
					{/each}
				</div>
				{#if split}
					<div class="line">
						<label class="label" for="second">Segundo medio</label>
						<select id="second" bind:value={second}>
							{#each methods.filter(([m]) => m !== payment) as [value, label] (value)}
								<option {value}>{label}</option>
							{/each}
						</select>
					</div>
					<div class="line">
						<label class="label" for="split">Con {paymentLabels[split.typedMethod]}</label>
						<input
							id="split"
							class="num"
							bind:this={splitBox}
							bind:value={splitTyped}
							placeholder="0"
						/>
					</div>
					<div class="line">
						<span class="label">Con {paymentLabels[split.restMethod]}</span>
						<output class="sub">{split.rest === null ? '—' : formatCents(split.rest)}</output>
					</div>
					<button type="button" class="secondary small" onclick={closeSplit}>Un solo medio</button>
				{:else}
					<button type="button" class="secondary small" onclick={openSplit}>Dividir pago</button>
				{/if}
			</fieldset>
		{/if}
		<div class="total">
			<span class="label">Total a cobrar</span>
			<output class="big">{formatCents(Math.max(total, 0))}</output>
			<button
				class="primary charge"
				disabled={!cart.length || !pricesReady || (short.length > 0 && !online && !fair)}
				onclick={() => complete()}
			>
				Completar venta <kbd>F12</kbd>
			</button>
		</div>
	</aside>
</div>

<style>
	.fair.on {
		background: var(--yellow-tint);
	}
	.fair label {
		display: flex;
		align-items: center;
		gap: 8px;
	}
	.web {
		margin: 6px 0 0;
		font-weight: 700;
	}
	.fair p {
		margin: 6px 0 0;
	}
	.sale {
		display: grid;
		grid-template-columns: minmax(0, 1fr) 360px;
		height: 100%;
	}
	.work {
		padding: 16px 20px;
		overflow: auto;
	}
	.scan {
		display: flex;
		border: 2px solid var(--ink);
		margin-bottom: 12px;
	}
	.scan-label {
		background: var(--ink);
		color: var(--paper);
		font-family: var(--display);
		font-weight: 700;
		font-size: 15px;
		text-transform: uppercase;
		letter-spacing: 0.02em;
		display: flex;
		align-items: center;
		padding: 0 14px;
	}
	.scan input {
		flex: 1;
		border: 0;
		font-size: 18px;
		padding: 9px 12px;
		min-width: 0;
	}
	.scan input:focus-visible {
		outline: 0;
		background: #fffbe0;
	}
	.scan button {
		border: 0;
		border-left: 2px solid var(--ink);
	}
	.stage {
		display: grid;
		grid-template-columns: 150px minmax(0, 1fr) auto;
		gap: 0 20px;
		align-items: center;
		min-height: 92px;
		padding: 12px 0;
		margin-top: 4px;
		border-top: 6px solid var(--ink);
		border-bottom: 1px solid var(--ink);
	}
	.stage-meta {
		display: flex;
		flex-direction: column;
		gap: 6px;
		align-self: start;
	}
	.stage-meta .label {
		align-self: start;
		background: var(--cyan);
		color: var(--paper);
		padding: 1px 8px;
	}
	.stage-code {
		font:
			13px ui-monospace,
			'DejaVu Sans Mono',
			monospace;
		color: var(--muted);
		overflow-wrap: anywhere;
	}
	.stage-title {
		display: flex;
		flex-direction: column;
		gap: 4px;
		min-width: 0;
	}
	.stage-title strong {
		font-family: var(--display);
		font-size: 34px;
		line-height: 1.05;
		text-transform: uppercase;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.stage-empty {
		color: var(--muted);
		font-size: 16px;
	}
	.stage-price {
		font-family: var(--display);
		font-weight: 700;
		font-size: 40px;
		white-space: nowrap;
	}
	.cart .code {
		width: 1%;
	}
	input.qty,
	input.line-discount {
		width: 4.5em;
		text-align: right;
		min-height: 28px;
		padding: 2px 6px;
	}
	input.line-discount {
		width: 5em;
	}
	.nowrap {
		white-space: nowrap;
	}
	select.unit {
		width: auto;
		min-height: 28px;
		padding: 2px 4px;
	}
	.line #discount {
		width: 5.5em;
	}
	.short {
		margin: 10px 0 0;
	}
	.ask button {
		margin-left: 8px;
	}
	.pay {
		border-left: 2px solid var(--ink);
		display: flex;
		flex-direction: column;
		min-height: 0;
	}
	.block {
		padding: 14px 18px;
		border: 0;
		border-bottom: 1px solid var(--rule);
		margin: 0;
	}
	.line {
		display: flex;
		justify-content: space-between;
		align-items: center;
		padding: 3px 0;
	}
	.sub {
		font-size: 20px;
	}
	.line select:not(.unit),
	.line input {
		width: 130px;
	}
	legend {
		padding: 0;
		float: left;
		width: 100%;
		margin-bottom: 6px;
	}
	.methods {
		clear: both;
		display: grid;
		grid-template-columns: 1fr 1fr;
		border: 1px solid var(--ink);
	}
	.methods + * {
		margin-top: 8px;
	}
	.methods label {
		font-family: var(--display);
		font-weight: 700;
		text-transform: uppercase;
		font-size: 15px;
		text-align: center;
		padding: 8px 0;
		cursor: pointer;
		border-left: 1px solid var(--ink);
		border-top: 1px solid var(--ink);
	}
	.methods label:nth-child(odd) {
		border-left: 0;
	}
	.methods label:nth-child(-n + 2) {
		border-top: 0;
	}
	/* An odd one at the end takes the whole row. */
	.methods label:nth-child(odd):last-child {
		grid-column: 1 / -1;
	}
	.methods label:hover {
		background: var(--hover);
	}
	.methods label.on {
		background: var(--ink);
		color: var(--yellow);
	}
	.methods label:has(input:focus-visible) {
		outline: 3px solid var(--cyan);
		outline-offset: -3px;
	}
	.methods input {
		position: absolute;
		opacity: 0;
		pointer-events: none;
	}
	.total {
		margin-top: auto;
		background: var(--ink);
		color: var(--paper);
		padding: 16px 18px 18px;
		display: flex;
		flex-direction: column;
	}
	.total .label {
		color: var(--yellow);
	}
	.big {
		font-family: var(--display);
		font-weight: 700;
		font-size: 64px;
		line-height: 1;
		color: var(--yellow);
		text-align: right;
		margin: 6px 0 14px;
		overflow-wrap: anywhere;
	}
	.charge {
		display: flex;
		justify-content: space-between;
		align-items: center;
		font-size: 22px;
		padding: 12px 16px;
		border-color: var(--yellow);
	}
	.charge:disabled {
		background: #2e2e2e;
		border-color: #555;
		color: #9a9a9a;
	}
	.charge kbd {
		font-size: 13px;
		border-width: 2px;
		padding: 1px 6px;
	}
	@media (max-width: 1180px) {
		.sale {
			grid-template-columns: minmax(0, 1fr) 320px;
		}
		.stage {
			grid-template-columns: 120px minmax(0, 1fr) auto;
			gap: 0 14px;
		}
		.stage-title strong {
			font-size: 28px;
		}
		.stage-price {
			font-size: 32px;
		}
		.big {
			font-size: 56px;
		}
	}
</style>
