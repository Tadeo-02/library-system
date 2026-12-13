<script lang="ts">
	import { SvelteSet } from 'svelte/reactivity';
	import { api, type Kind, type PreviewLine, type PriceMode, type Product } from '#lib/api.ts';
	import { formatCents, parseCents, parsePercentBp, parseSignedCents } from '#lib/money.ts';

	// Find: text, kind and "same price" filters.
	let query = $state('');
	let kind = $state<Kind | ''>('');
	let samePrice = $state('');
	let rows = $state<Product[]>([]);
	const picked = new SvelteSet<number>();

	// Change.
	let mode = $state<PriceMode>('percent');
	let value = $state('');
	let roundTo = $state('1');
	let note = $state('');
	let preview = $state<PreviewLine[]>([]);
	let error = $state('');
	let notice = $state('');

	async function load() {
		const price = samePrice.trim() ? parseCents(samePrice) : null;
		if (samePrice.trim() && price === null) {
			error = 'Price filter is not a valid amount';
			return;
		}
		try {
			rows = await api.searchProducts(query, { kind: kind || null, price_cents: price });
			error = '';
		} catch (e) {
			error = String(e);
		}
	}

	$effect(() => {
		void query;
		void kind;
		void samePrice;
		load();
	});

	// Any change to the selection or the change makes the preview stale.
	$effect(() => {
		void picked.size;
		void mode;
		void value;
		void roundTo;
		preview = [];
	});

	const allPicked = $derived(rows.length > 0 && rows.every((r) => picked.has(r.id)));

	function toggle(id: number) {
		if (picked.has(id)) picked.delete(id);
		else picked.add(id);
	}

	function toggleAll() {
		const unpick = allPicked;
		for (const r of rows) {
			if (unpick) picked.delete(r.id);
			else picked.add(r.id);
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

<h1>Bulk price change</h1>
<p class="muted">
	Pick products (e.g. every comic at the same price), then set a new price, add or take off an
	amount, or raise or lower by a percentage.
</p>
{#if error}<p class="error" role="alert">{error}</p>{/if}
{#if notice}<p class="ok">{notice}</p>{/if}

<div class="row">
	<input type="search" bind:value={query} placeholder="Search" style="flex: 1" />
	<select bind:value={kind} aria-label="Kind">
		<option value="">All kinds</option>
		<option value="book">Books</option>
		<option value="comic">Comics</option>
		<option value="other">Other</option>
	</select>
	<label>Price is <input class="num" bind:value={samePrice} placeholder="any" /></label>
</div>

<table>
	<thead>
		<tr>
			<th>
				<input
					type="checkbox"
					checked={allPicked}
					onchange={toggleAll}
					aria-label="Pick all shown"
				/>
			</th>
			<th>Kind</th><th>Title</th><th>Series #</th><th class="num">Price</th>
		</tr>
	</thead>
	<tbody>
		{#each rows as p (p.id)}
			<tr class:selected={picked.has(p.id)}>
				<td>
					<input
						type="checkbox"
						checked={picked.has(p.id)}
						onchange={() => toggle(p.id)}
						aria-label="Pick {p.title}"
					/>
				</td>
				<td>{p.kind}</td>
				<td>{p.title}</td>
				<td>{p.series ?? ''} {p.issue_number ?? ''}</td>
				<td class="num">{formatCents(p.price_cents)}</td>
			</tr>
		{:else}
			<tr><td colspan="5" class="muted">No products match.</td></tr>
		{/each}
	</tbody>
</table>

<h2>{picked.size} picked</h2>
<div class="row">
	<select bind:value={mode} aria-label="Change type">
		<option value="percent">Change by %</option>
		<option value="amount">Change by amount</option>
		<option value="set">Set price to</option>
	</select>
	<input
		class="num"
		bind:value
		placeholder={mode === 'percent' ? '10 or -5' : mode === 'amount' ? '1.00 or -0.50' : '9.99'}
		aria-label="Value"
	/>
	<label>
		Round to
		<select bind:value={roundTo}>
			<option value="1">0.01</option>
			<option value="5">0.05</option>
			<option value="10">0.10</option>
			<option value="50">0.50</option>
			<option value="100">1.00</option>
		</select>
	</label>
	<input bind:value={note} placeholder="Note (e.g. supplier raise)" />
	<button class="secondary" disabled={!picked.size} onclick={doPreview}>Preview</button>
</div>

{#if preview.length}
	<table>
		<thead>
			<tr>
				<th>Title</th><th class="num">Old</th><th class="num">New</th><th class="num">Diff</th>
			</tr>
		</thead>
		<tbody>
			{#each preview as l (l.product_id)}
				<tr>
					<td>{l.title}</td>
					<td class="num">{formatCents(l.old_price_cents)}</td>
					<td class="num">{formatCents(l.new_price_cents)}</td>
					<td class="num">{formatCents(l.new_price_cents - l.old_price_cents)}</td>
				</tr>
			{/each}
		</tbody>
	</table>
	<p class="row"><button onclick={apply}>Apply to {preview.length} product(s)</button></p>
{/if}

<style>
	th:first-child {
		width: 2em;
	}
	.row {
		margin: 6px 0;
	}
</style>
