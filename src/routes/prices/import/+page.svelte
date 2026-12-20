<script lang="ts">
	import { resolve } from '$app/paths';
	import { SvelteSet } from 'svelte/reactivity';
	import { api, type ImportPreview, type PriceListFile } from '#lib/api.ts';
	import { count, kindLabels } from '#lib/labels.ts';
	import { formatCents } from '#lib/money.ts';
	import {
		columnName,
		findColumns,
		listRows,
		type Columns,
		type ListRow
	} from '#lib/price-list.ts';

	// A publisher's price list (prices rules 16 to 22): pick the file, check the columns, see the changes, apply.
	let file = $state.raw<PriceListFile | null>(null);
	let sheet = $state(0);
	let cols = $state<Columns>({ header: 0, code: 0, price: 1, title: null });
	let preview = $state.raw<ImportPreview | null>(null);
	// The rows sent to the database: `preview` names them by their place here.
	let sent = $state.raw<ListRow[]>([]);
	let unreadable = $state.raw<ListRow[]>([]);
	// Products the clerk took out of the change (rule 22).
	const skipped = new SvelteSet<number>();
	let error = $state('');
	let notice = $state('');
	let busy = $state(false);
	// After applying, only the rows to load by hand stay on screen (rule 21).
	let applied = $state(false);

	const rows = $derived(file?.sheets[sheet]?.rows ?? []);
	const headerCells = $derived(rows[cols.header] ?? []);
	const width = $derived(Math.max(1, ...rows.slice(0, 50).map((r) => r.length)));
	const chosen = $derived(preview?.lines.filter((l) => !skipped.has(l.product_id)) ?? []);
	// Rows to load by hand (rule 21), in the order of the file.
	const byHand = $derived.by(() => {
		if (!preview) return [];
		const reason = (rows: number[], text: string) =>
			rows.map((i) => ({ ...sent[i], reason: text }));
		return [
			...reason(preview.missing, 'No está en el catálogo'),
			...reason(preview.rounded, 'Código redondeado por la planilla'),
			...reason(preview.repeated, 'Dos precios distintos para el mismo producto'),
			...unreadable.map((r) => ({ ...r, reason: 'No se puede leer el precio' }))
		].sort((a, b) => a.row - b.row);
	});

	function columnLabel(i: number) {
		const head = headerCells[i]?.trim();
		return head ? `${columnName(i)} · ${head}` : columnName(i);
	}

	function useSheet(i: number) {
		sheet = i;
		const found = file ? findColumns(file.sheets[i].rows) : null;
		cols = found ?? { header: 0, code: 0, price: Math.min(1, width - 1), title: null };
		preview = null;
		if (!found) error = 'No se encontraron las columnas del código y del precio. Elegirlas abajo.';
	}

	async function pick() {
		error = notice = '';
		try {
			const picked = await api.openPriceList();
			if (!picked) return;
			file = picked;
			useSheet(0);
		} catch (e) {
			error = String(e);
		}
	}

	async function check() {
		error = notice = '';
		const all = listRows(rows, cols);
		sent = all.filter((r) => r.price_cents !== null);
		unreadable = all.filter((r) => r.price_cents === null);
		skipped.clear();
		applied = false;
		try {
			preview = await api.previewPriceImport(
				sent.map((r) => ({ code: r.code, price_cents: r.price_cents as number }))
			);
		} catch (e) {
			preview = null;
			error = String(e);
		}
	}

	async function apply() {
		if (!file || !chosen.length) return;
		error = notice = '';
		busy = true;
		try {
			const done = await api.applyPriceImport(
				chosen.map((l) => ({ product_id: l.product_id, price_cents: l.list_price_cents })),
				file.file_name
			);
			notice = `Se cambiaron ${count(done.changed, 'precio', 'precios')}. Se puede deshacer en Historial (F6).`;
			applied = true;
		} catch (e) {
			error = String(e);
		} finally {
			busy = false;
		}
	}

	// Changing a column makes the preview stale.
	$effect(() => {
		void cols.header;
		void cols.code;
		void cols.price;
		void cols.title;
		preview = null;
	});
</script>

<section class="page">
	<h1>Importar lista de precios</h1>
	<p class="muted">
		La lista de aumentos de una editorial, en Excel o CSV. Cada fila se busca por ISBN o código de
		barras y toma el precio nuevo. Lo que no está en el catálogo queda en una lista para cargarlo a
		mano. <a href={resolve('/prices')}>Volver a Precios</a>
	</p>
	{#if error}<p class="error" role="alert">{error}</p>{/if}
	{#if notice}<p class="ok" role="status">{notice}</p>{/if}

	<div class="row">
		<button onclick={pick}>Elegir archivo</button>
		{#if file}<span class="code">{file.file_name}</span>{/if}
	</div>

	{#if file}
		<div class="cols">
			{#if file.sheets.length > 1}
				<label>
					<span class="label">Hoja</span>
					<select value={sheet} onchange={(e) => useSheet(Number(e.currentTarget.value))}>
						{#each file.sheets as s, i (i)}<option value={i}>{s.name}</option>{/each}
					</select>
				</label>
			{/if}
			<label>
				<span class="label">Fila de títulos</span>
				<input
					class="num"
					type="number"
					min="1"
					max={rows.length}
					value={cols.header + 1}
					onchange={(e) => (cols.header = Math.max(0, Number(e.currentTarget.value) - 1))}
				/>
			</label>
			<label>
				<span class="label">Código (ISBN)</span>
				<select bind:value={cols.code}>
					{#each { length: width }, i (i)}<option value={i}>{columnLabel(i)}</option>{/each}
				</select>
			</label>
			<label>
				<span class="label">Precio nuevo</span>
				<select bind:value={cols.price}>
					{#each { length: width }, i (i)}<option value={i}>{columnLabel(i)}</option>{/each}
				</select>
			</label>
			<label>
				<span class="label">Título</span>
				<select bind:value={cols.title}>
					<option value={null}>—</option>
					{#each { length: width }, i (i)}<option value={i}>{columnLabel(i)}</option>{/each}
				</select>
			</label>
			<button class="secondary" onclick={check}>Ver cambios</button>
		</div>
	{/if}

	{#if preview && !applied}
		<h2>
			<span>{count(preview.lines.length, 'precio cambia', 'precios cambian')}</span>
			<span class="muted">
				{count(preview.unchanged, 'ya tiene ese precio', 'ya tienen ese precio')}
			</span>
		</h2>
		{#if preview.lines.length}
			<table>
				<thead>
					<tr>
						<th></th><th>Código</th><th>Título</th><th>Clase</th><th class="num">
							Precio actual
						</th><th class="num"> Precio nuevo </th><th></th>
					</tr>
				</thead>
				<tbody>
					{#each preview.lines as l (l.product_id)}
						<tr class:skipped={skipped.has(l.product_id)}>
							<td>
								<input
									type="checkbox"
									aria-label="Cambiar {l.title}"
									checked={!skipped.has(l.product_id)}
									onchange={() =>
										skipped.has(l.product_id)
											? skipped.delete(l.product_id)
											: skipped.add(l.product_id)}
								/>
							</td>
							<td class="code">{l.code}</td>
							<td>{l.title}</td>
							<td>{kindLabels[l.kind]}</td>
							<td class="num">{formatCents(l.old_price_cents)}</td>
							<td class="num">{formatCents(l.new_price_cents)}</td>
							<td>
								{#if l.new_price_cents < l.old_price_cents}<span class="warn">Baja</span>{/if}
								{#if l.shared}<span class="muted">Código compartido</span>{/if}
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
			<div class="row">
				<button disabled={busy || !chosen.length} onclick={apply}>
					Aplicar {count(chosen.length, 'precio', 'precios')}
				</button>
			</div>
		{/if}
	{/if}
	{#if preview}
		{#if byHand.length}
			<h2>
				<span>Para cargar a mano</span><span class="muted">
					{count(byHand.length, 'fila', 'filas')}
				</span>
			</h2>
			<table>
				<thead>
					<tr>
						<th class="num">Fila</th><th>Código</th><th>Título</th><th class="num">Precio</th><th>
							Motivo
						</th>
					</tr>
				</thead>
				<tbody>
					{#each byHand as r (r.row)}
						<tr>
							<td class="num">{r.row + 1}</td>
							<td class="code">{r.code}</td>
							<td>{r.title}</td>
							<td class="num">{r.price_cents === null ? '' : formatCents(r.price_cents)}</td>
							<td>{r.reason}</td>
						</tr>
					{/each}
				</tbody>
			</table>
		{/if}
	{/if}
</section>

<style>
	.page {
		padding: 16px 20px;
		overflow: auto;
		height: 100%;
	}
	.row {
		display: flex;
		align-items: center;
		gap: 10px;
		margin: 10px 0;
	}
	.cols {
		display: flex;
		flex-wrap: wrap;
		align-items: end;
		gap: 10px;
		margin: 10px 0;
	}
	.cols label {
		display: grid;
		gap: 2px;
	}
	.cols input.num {
		width: 6em;
	}
	tr.skipped td {
		color: var(--muted);
		text-decoration: line-through;
	}
	.warn {
		margin-right: 6px;
	}
</style>
