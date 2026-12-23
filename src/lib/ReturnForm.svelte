<script lang="ts">
	import { api, type Payment, type Sale } from '#lib/api.ts';
	import { paymentLabels } from '#lib/labels.ts';
	import { formatCents } from '#lib/money.ts';

	// Return some items of a sale (sales rules 12 and 13). The app works out the money.
	let { sale, ondone, oncancel }: { sale: Sale; ondone: () => void; oncancel: () => void } =
		$props();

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
	const methods: Payment[] = sale.second_payment
		? [sale.payment_method, sale.second_payment.method]
		: [sale.payment_method];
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

	async function save() {
		if (saving) return;
		saving = true;
		try {
			await api.createReturn(request);
			ondone();
		} catch (e) {
			error = String(e);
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
	<div class="foot">
		{#if methods.length > 1}
			<label>
				<span class="label">Devolver por</span>
				<select bind:value={method}>
					{#each methods as m (m)}<option value={m}>{paymentLabels[m]}</option>{/each}
				</select>
			</label>
		{/if}
		<span>
			{#if amount === null}
				Elegir cuántas unidades vuelven.
			{:else}
				Devolver <b>{formatCents(amount)}</b> por {paymentLabels[method]}. {allDamaged
					? 'Lo dañado no vuelve al stock: queda como pérdida.'
					: someDamaged
						? 'Los productos vuelven al stock, menos lo dañado, que queda como pérdida.'
						: 'Los productos vuelven al stock.'}
				{#if method === 'web'}La plata se devuelve desde la web, no desde la caja.{/if}
			{/if}
		</span>
		<button class="danger small" disabled={amount === null || saving} onclick={save}>
			Devolver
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
