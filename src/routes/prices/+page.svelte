<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { SvelteSet } from 'svelte/reactivity';
	import {
		api,
		type PreviewLine,
		type PriceMode,
		type Product,
		type ProductOptions
	} from '#lib/api.ts';
	import { count } from '#lib/labels.ts';
	import { formatCents, parseCents, parsePercentBp, parseSignedCents } from '#lib/money.ts';
	import { handOver } from '#lib/price-list-file.ts';
	import { noFilters, seriesLabel, toFilter } from '#lib/product.ts';
	import ProductFilters from '#lib/ProductFilters.svelte';
	import ProductName from '#lib/ProductName.svelte';

	// Find: text, publisher, series, tags and "same price".
	let choice = $state(noFilters());
	let options = $state<ProductOptions | null>(null);
	let samePrice = $state('');
	let rows = $state<Product[]>([]);
	// Every match, also the ones past the end of the list: "pick all" must not miss any.
	let matchIds = $state.raw<number[]>([]);
	const picked = new SvelteSet<number>();

	// Change.
	let mode = $state<PriceMode>('percent');
	let value = $state('');
	let note = $state('');
	let preview = $state<PreviewLine[]>([]);
	let error = $state('');
	let notice = $state('');

	// While the file dialog is open.
	let opening = $state(false);

	/** Open a publisher's list right here; closing the dialog stays on this screen (rule 16). */
	async function importList() {
		error = notice = '';
		opening = true;
		try {
			const file = await api.openPriceList();
			if (!file) return;
			handOver(file);
			await goto(resolve('/prices/import'));
		} catch (e) {
			error = String(e);
		} finally {
			opening = false;
		}
	}

	let latest = 0;
	async function load() {
		const request = ++latest;
		const price = samePrice.trim() ? parseCents(samePrice) : null;
		if (samePrice.trim() && price === null) {
			error = 'El precio del filtro no es un monto válido';
			return;
		}
		try {
			const filter = { ...toFilter(choice), price_cents: price };
			const [page, ids] = await Promise.all([
				api.searchProducts(choice.query, filter),
				api.matchingProductIds(choice.query, filter)
			]);
			if (request !== latest) return; // a newer search is on its way
			rows = page.items;
			matchIds = ids;
			error = '';
		} catch (e) {
			error = String(e);
		}
	}

	$effect(() => {
		load();
	});

	api.productOptions().then(
		(o) => (options = o),
		(e) => (error = String(e))
	);

	// Any change to the selection or the change makes the preview stale.
	$effect(() => {
		void picked.size;
		void mode;
		void value;
		preview = [];
	});

	const allPicked = $derived(matchIds.length > 0 && matchIds.every((id) => picked.has(id)));

	function toggle(id: number) {
		if (picked.has(id)) picked.delete(id);
		else picked.add(id);
	}

	function toggleAll() {
		const unpick = allPicked;
		for (const id of matchIds) {
			if (unpick) picked.delete(id);
			else picked.add(id);
		}
	}

	function parsedValue(): number | null {
		if (mode === 'percent') return parsePercentBp(value);
		if (mode === 'amount') return parseSignedCents(value);
		return parseCents(value);
	}

	function change() {
		const v = parsedValue();
		if (v === null) throw new Error('Escribir un valor válido');
		return {
			product_ids: [...picked],
			mode,
			value: v,
			note
		};
	}

	async function doPreview() {
		notice = '';
		try {
			preview = await api.previewPriceChange(change());
			error = '';
		} catch (e) {
			error = e instanceof Error ? e.message : String(e);
		}
	}

	async function apply() {
		try {
			const res = await api.applyPriceChange(change());
			notice = `${res.changed === 1 ? 'Se actualizó' : 'Se actualizaron'} ${count(res.changed, 'precio', 'precios')}. Guardado como cambio #${res.batch_id}.`;
			error = '';
			preview = [];
			picked.clear();
			value = note = '';
			await load();
		} catch (e) {
			error = e instanceof Error ? e.message : String(e);
		}
	}
</script>

<div class="layout">
	<section class="list">
		<div class="title">
			<h1>Cambiar precios</h1>
			<button class="secondary" disabled={opening} onclick={importList}>
				Importar lista de una editorial
			</button>
		</div>
		<p class="muted intro">
			Elegir productos (por ejemplo, todos los que tienen el mismo precio, o una línea entera) y
			después fijar un precio, sumar o restar un monto, o cambiar por porcentaje.
		</p>
		<ProductFilters bind:choice {options}>
			<label class="same">
				<span class="label">Precio actual</span>
				<input class="num" bind:value={samePrice} placeholder="todos" />
			</label>
		</ProductFilters>
		<div class="count">
			<button class="secondary small" disabled={!matchIds.length} onclick={toggleAll}>
				{allPicked ? 'Quitar' : 'Elegir'} todos ({matchIds.length})
			</button>
			<span class="muted" role="status">
				{count(matchIds.length, 'resultado', 'resultados')}{matchIds.length > rows.length
					? `, se muestran los primeros ${rows.length}`
					: ''}
			</span>
		</div>

		<table>
			<thead>
				<tr>
					<th class="pick">
						<input
							type="checkbox"
							checked={allPicked}
							onchange={toggleAll}
							aria-label="Elegir los {matchIds.length} resultados"
						/>
					</th>
					<th>Título</th><th>Serie</th><th class="num">Precio</th>
				</tr>
			</thead>
			<tbody>
				{#each rows as p (p.id)}
					<tr class="clickable" class:selected={picked.has(p.id)} onclick={() => toggle(p.id)}>
						<td class="pick">
							<input
								type="checkbox"
								checked={picked.has(p.id)}
								onclick={(e) => e.stopPropagation()}
								onchange={() => toggle(p.id)}
								aria-label="Elegir {p.title}"
							/>
						</td>
						<td><ProductName product={p} /></td>
						<td>{seriesLabel(p)}</td>
						<td class="num">{formatCents(p.price_cents)}</td>
					</tr>
				{:else}
					<tr><td colspan="4" class="empty">Ningún producto coincide.</td></tr>
				{/each}
			</tbody>
		</table>
	</section>

	<aside class="panel">
		<h2><span>Cambio</span><span>{count(picked.size, 'elegido', 'elegidos')}</span></h2>
		{#if error}<p class="error" role="alert">{error}</p>{/if}
		{#if notice}<p class="ok" role="status">{notice}</p>{/if}
		<div class="form">
			<label>
				<span class="label">Cambio</span>
				<select bind:value={mode}>
					<option value="percent">Cambiar por %</option>
					<option value="amount">Sumar o restar</option>
					<option value="set">Fijar precio</option>
				</select>
			</label>
			<label>
				<span class="label">Valor</span>
				<input
					class="num"
					bind:value
					placeholder={mode === 'percent' ? '10 o -5' : mode === 'amount' ? '500 o -500' : '9.000'}
				/>
			</label>
			<label>
				<span class="label">Nota</span>
				<input bind:value={note} placeholder="ej.: aumento del proveedor" />
			</label>
		</div>
		<p class="muted rounding">
			El merch se redondea a $ 100. Los libros y cómics quedan con el precio exacto.
		</p>
		<button class="secondary wide" disabled={!picked.size} onclick={doPreview}>Vista previa</button>

		{#if preview.length}
			<h2>
				<span>Vista previa</span><span>{count(preview.length, 'producto', 'productos')}</span>
			</h2>
			<table class="preview">
				<colgroup><col /><col class="c-price" /><col class="c-diff" /></colgroup>
				<thead>
					<tr><th>Título</th><th class="num">Antes → ahora</th><th class="num">Dif.</th></tr>
				</thead>
				<tbody>
					{#each preview as l (l.product_id)}
						<tr>
							<td class="title" title={l.title}>{l.title}</td>
							<td class="num">
								<s class="muted">{formatCents(l.old_price_cents)}</s>
								<b>{formatCents(l.new_price_cents)}</b>
							</td>
							<td class="num">{formatCents(l.new_price_cents - l.old_price_cents)}</td>
						</tr>
					{/each}
				</tbody>
			</table>
			<button class="primary wide apply" onclick={apply}>
				Aplicar a {count(preview.length, 'producto', 'productos')}
			</button>
		{/if}
	</aside>
</div>

<style>
	.title {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: 12px;
	}
	.layout {
		display: grid;
		grid-template-columns: minmax(0, 1fr) 420px;
		height: 100%;
	}
	.list {
		padding: 16px 20px;
		overflow: auto;
	}
	.intro {
		margin: 0 0 10px;
		max-width: 70ch;
	}
	.count {
		display: flex;
		align-items: center;
		gap: 10px;
		margin: 0 0 4px;
	}
	.same {
		display: flex;
		align-items: center;
		gap: 6px;
	}
	.pick {
		width: 32px;
	}
	.panel {
		border-left: 2px solid var(--ink);
		padding: 16px 18px;
		overflow: auto;
	}
	.panel h2:first-child {
		margin-top: 0;
	}
	.form {
		display: grid;
		gap: 6px;
		margin: 10px 0 12px;
	}
	.form label {
		display: grid;
		grid-template-columns: 6em 1fr;
		align-items: center;
	}
	.form input.num {
		width: auto;
	}
	.rounding {
		margin: 0 0 10px;
	}
	.wide {
		width: 100%;
	}
	.apply {
		margin-top: 12px;
		font-size: 18px;
		padding: 10px;
	}
	s {
		margin-right: 6px;
	}
	.preview {
		table-layout: fixed;
	}
	.preview .c-price {
		width: 190px;
	}
	.preview .c-diff {
		width: 96px;
	}
	.preview .title {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	@media (max-width: 1180px) {
		.layout {
			grid-template-columns: minmax(0, 1fr) 420px;
		}
	}
</style>
