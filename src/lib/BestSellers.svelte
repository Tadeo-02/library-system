<script lang="ts">
	import { api, type BestSeller, type Kind } from './api.ts';
	import { formatCents } from './money.ts';
	import ProductName from './ProductName.svelte';
	import { monthName } from './reports.ts';
	import { session } from './session.svelte.ts';

	interface Props {
		year: number;
		/** `month`: 1 to 12, or null for the whole year. A new object each time the clerk picks one. */
		picked: { month: number | null };
	}
	let { year, picked }: Props = $props();
	const month = $derived(picked.month);

	const period = $derived(month ? `${monthName(month)} ${year}` : `Año ${year}`);
	let kind = $state<Kind | ''>('');
	let list = $state<BestSeller[] | null>(null);
	let error = $state('');
	let heading = $state<HTMLElement>();
	/** Only the last request counts: the period or the kind may change while one loads. */
	let last = 0;

	async function load(...of: Parameters<typeof api.bestSellers>) {
		const mine = ++last;
		try {
			const loaded = await api.bestSellers(...of);
			if (mine !== last) return;
			list = loaded;
			error = '';
		} catch (e) {
			if (mine !== last) return;
			list = null;
			error = String(e);
		}
	}

	$effect(() => {
		if (session.locked) return;
		load(year, month, kind || null);
	});

	// The list is below the months: bring it up on every pick, the same period again too.
	$effect(() => {
		void picked;
		heading?.scrollIntoView({ block: 'start' });
	});
</script>

<div class="best">
	<h2 bind:this={heading}>Los más vendidos · {period}</h2>
	<div class="row filter">
		<select bind:value={kind} aria-label="Clase">
			<option value="">Clase: todo</option>
			<option value="book">Libros</option>
			<option value="comic">Cómics</option>
			<option value="other">Merch</option>
		</select>
		<span class="muted">Hasta 50 productos, por unidades. Ya están restadas las devoluciones.</span>
	</div>
	{#if error}<p class="error" role="alert">{error}</p>{/if}
	{#if list}
		<table>
			<thead>
				<tr>
					<th class="num place">#</th><th>Producto</th><th class="num">Unidades</th>
					<th class="num">Total</th><th class="num">Stock hoy</th>
				</tr>
			</thead>
			<tbody>
				{#each list as b, i (b.product.id)}
					<tr>
						<td class="num place">{i + 1}</td>
						<td>
							<ProductName product={b.product} />
							{#if !b.product.active}<span class="muted">· Desactivado</span>{/if}
						</td>
						<td class="num">{b.qty.toLocaleString('es-AR')}</td>
						<td class="num">{formatCents(b.total_cents)}</td>
						<td class="num" class:warn={b.product.stock_qty <= 0}>{b.product.stock_qty}</td>
					</tr>
				{:else}
					<tr><td colspan="5" class="empty">No hay productos vendidos en este período.</td></tr>
				{/each}
			</tbody>
		</table>
	{/if}
</div>

<style>
	/* Room to bring the heading to the top even when the list is short. */
	.best {
		min-height: calc(100vh - 80px);
	}
	.filter {
		margin-bottom: 10px;
	}
	.place {
		width: 1%;
	}
</style>
