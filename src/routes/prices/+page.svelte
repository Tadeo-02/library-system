<script lang="ts">
	import { SvelteSet } from 'svelte/reactivity';
	import {
		api,
		type PreviewLine,
		type PriceMode,
		type Product,
		type ProductOptions
	} from '#lib/api.ts';
	import { formatCents, parseCents, parsePercentBp, parseSignedCents } from '#lib/money.ts';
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
	let roundTo = $state('1');
	let note = $state('');
	let preview = $state<PreviewLine[]>([]);
	let error = $state('');
	let notice = $state('');

	let latest = 0;
	async function load() {
		const request = ++latest;
		const price = samePrice.trim() ? parseCents(samePrice) : null;
		if (samePrice.trim() && price === null) {
			error = 'Price filter is not a valid amount';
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
		void roundTo;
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
		if (v === null) throw new Error('Enter a valid value');
		return {
			product_ids: [...picked],
			mode,
			value: v,
			round_to_cents: Number(roundTo),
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
			notice = `Updated ${res.changed} price(s). Saved as change #${res.batch_id}.`;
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
		<h1>Bulk prices</h1>
		<p class="muted intro">
			Pick products (e.g. every comic at the same price, or a whole publisher line), then set a new
			price, add or take off an amount, or raise or lower by a percentage.
		</p>
		<ProductFilters bind:choice {options}>
			<label class="same">
				<span class="label">Price is</span>
				<input class="num" bind:value={samePrice} placeholder="any" />
			</label>
		</ProductFilters>
		<div class="count">
			<button class="secondary small" disabled={!matchIds.length} onclick={toggleAll}>
				{allPicked ? 'Unpick' : 'Pick'} all {matchIds.length}
			</button>
			<span class="muted" role="status">
				{matchIds.length}
				{matchIds.length === 1 ? 'match' : 'matches'}{matchIds.length > rows.length
					? `, first ${rows.length} shown`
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
							aria-label="Pick all {matchIds.length} matches"
						/>
					</th>
					<th>Title</th><th>Series #</th><th class="num">Price</th>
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
								aria-label="Pick {p.title}"
							/>
						</td>
						<td><ProductName product={p} /></td>
						<td>{seriesLabel(p)}</td>
						<td class="num">{formatCents(p.price_cents)}</td>
					</tr>
				{:else}
					<tr><td colspan="4" class="empty">No products match.</td></tr>
				{/each}
			</tbody>
		</table>
	</section>

	<aside class="panel">
		<h2><span>Change</span><span>{picked.size} picked</span></h2>
		{#if error}<p class="error" role="alert">{error}</p>{/if}
		{#if notice}<p class="ok" role="status">{notice}</p>{/if}
		<div class="form">
			<label>
				<span class="label">Change</span>
				<select bind:value={mode}>
					<option value="percent">Change by %</option>
					<option value="amount">Change by amount</option>
					<option value="set">Set price to</option>
				</select>
			</label>
			<label>
				<span class="label">Value</span>
				<input
					class="num"
					bind:value
					placeholder={mode === 'percent'
						? '10 or -5'
						: mode === 'amount'
							? '1.00 or -0.50'
							: '9.99'}
				/>
			</label>
			<label>
				<span class="label">Round to</span>
				<select bind:value={roundTo}>
					<option value="1">0.01</option>
					<option value="5">0.05</option>
					<option value="10">0.10</option>
					<option value="50">0.50</option>
					<option value="100">1.00</option>
				</select>
			</label>
			<label>
				<span class="label">Note</span>
				<input bind:value={note} placeholder="e.g. supplier raise" />
			</label>
		</div>
		<button class="secondary wide" disabled={!picked.size} onclick={doPreview}>Preview</button>

		{#if preview.length}
			<h2><span>Preview</span><span>{preview.length} products</span></h2>
			<table class="preview">
				<colgroup><col /><col class="c-price" /><col class="c-diff" /></colgroup>
				<thead>
					<tr><th>Title</th><th class="num">Old → new</th><th class="num">Diff</th></tr>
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
				Apply to {preview.length} product(s)
			</button>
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
