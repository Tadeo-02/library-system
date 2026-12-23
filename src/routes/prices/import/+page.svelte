<script lang="ts">
	import { resolve } from '$app/paths';
	import { SvelteSet } from 'svelte/reactivity';
	import { api, type ImportPreview, type PriceListFile } from '#lib/api.ts';
	import { count, kindLabels } from '#lib/labels.ts';
	import { formatCents } from '#lib/money.ts';
	import { columnName, findColumns, headerAbove, listRows, type ListRow } from '#lib/price-list.ts';
	import { takeOver } from '#lib/price-list-file.ts';

	// A publisher's price list (prices rules 16 to 22): open the file, see the changes, apply.
	let file = $state.raw<PriceListFile | null>(null);
	let sheet = $state(0);
	// Where the app found the header. Null when it didn't: the clerk picks the columns (rule 17).
	let header = $state<number | null>(null);
	let code = $state<number | null>(null);
	let price = $state<number | null>(null);
	let title = $state<number | null>(null);
	// The column selects show only when the app didn't find them or the clerk wants others.
	let choosing = $state(false);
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
	const headerCells = $derived(header === null ? [] : (rows[header] ?? []));
	// The start of the file, to tell its columns apart.
	const sampleStart = $derived(
		header ??
			Math.max(
				0,
				rows.findIndex((r) => r.filter((c) => c.trim()).length > 1)
			)
	);
	const sample = $derived(rows.slice(sampleStart, sampleStart + 6));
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
			...reason(preview.zero, 'La lista trae precio $ 0'),
			...unreadable.map((r) => ({ ...r, reason: 'No se puede leer el precio' }))
		].sort((a, b) => a.row - b.row);
	});

	function columnLabel(i: number) {
		const head = headerCells[i]?.trim();
		return head ? `${columnName(i)} · ${head}` : columnName(i);
	}

	/** Read a sheet. With its columns found, the changes show right away. */
	async function useSheet(i: number) {
		stale(); // also drops the answer of another sheet that is still on its way
		sheet = i;
		const found = findColumns(rows);
		header = found?.header ?? null;
		code = found?.code ?? null;
		price = found?.price ?? null;
		title = found?.title ?? null;
		choosing = !found;
		applied = false;
		error = notice = '';
		if (found) await check();
	}

	async function useFile(opened: PriceListFile) {
		file = opened;
		// Start on the sheet that has the prices: a workbook can open with a cover.
		await useSheet(
			Math.max(
				0,
				opened.sheets.findIndex((s) => findColumns(s.rows))
			)
		);
	}

	async function pick() {
		error = '';
		busy = true;
		try {
			const opened = await api.openPriceList();
			if (opened) await useFile(opened);
		} catch (e) {
			error = String(e);
		} finally {
			busy = false;
		}
	}

	let latest = 0;
	async function check() {
		if (code === null || price === null) return;
		const request = ++latest;
		error = notice = '';
		const all = listRows(rows, {
			header: header ?? headerAbove(rows, code, price),
			code,
			price,
			title
		});
		const readable = all.filter((r) => r.price_cents !== null);
		try {
			const found = await api.previewPriceImport(
				readable.map((r) => ({ code: r.code, price_cents: r.price_cents as number }))
			);
			if (request !== latest) return; // the columns changed meanwhile
			sent = readable;
			unreadable = all.filter((r) => r.price_cents === null);
			applied = false;
			preview = found;
			choosing = false;
		} catch (e) {
			if (request !== latest) return;
			preview = null;
			choosing = true;
			error = String(e);
		}
	}

	/** Another column was picked: the changes on screen are no longer the list's. */
	function stale() {
		latest++;
		preview = null;
		skipped.clear();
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

	const handed = takeOver();
	if (handed) useFile(handed);
</script>

<section class="page">
	<div class="head">
		<h1>Importar lista de precios</h1>
		<a href={resolve('/prices')}>Volver a Precios</a>
	</div>
	{#if error}<p class="error" role="alert">{error}</p>{/if}
	{#if notice}<p class="ok" role="status">{notice}</p>{/if}

	{#if !file}
		<p class="muted intro">
			La lista de aumentos de una editorial, en Excel o CSV. Cada fila se busca por ISBN o código de
			barras y toma el precio nuevo. Nada cambia hasta tocar Aplicar.
		</p>
		<button disabled={busy} onclick={pick}>Elegir archivo</button>
	{:else}
		<div class="file">
			<b class="name">{file.file_name}</b>
			{#if file.sheets.length > 1}
				<label>
					<span class="label">Hoja</span>
					<select
						value={sheet}
						disabled={busy}
						onchange={(e) => useSheet(Number(e.currentTarget.value))}
					>
						{#each file.sheets as s, i (i)}<option value={i}>{s.name}</option>{/each}
					</select>
				</label>
			{/if}
			{#if !choosing && code !== null && price !== null}
				<span>
					<span class="label">Código</span>
					{columnLabel(code)}
				</span>
				<span>
					<span class="label">Precio nuevo</span>
					{columnLabel(price)}
				</span>
				{#if !applied}
					<button class="secondary small" disabled={busy} onclick={() => (choosing = true)}>
						Cambiar columnas
					</button>
				{/if}
			{/if}
			<button class="secondary other" disabled={busy} onclick={pick}>Elegir otro archivo</button>
		</div>

		{#if choosing}
			<p>
				{header === null
					? 'La app no encontró las columnas. Elegir la del código y la del precio nuevo.'
					: 'Elegir la columna del código y la del precio nuevo.'}
			</p>
			<div class="cols">
				<label>
					<span class="label">Código (ISBN)</span>
					<select bind:value={code} disabled={busy} onchange={stale}>
						<option value={null} disabled>Elegir…</option>
						{#each { length: width }, i (i)}<option value={i}>{columnLabel(i)}</option>{/each}
					</select>
				</label>
				<label>
					<span class="label">Precio nuevo</span>
					<select bind:value={price} disabled={busy} onchange={stale}>
						<option value={null} disabled>Elegir…</option>
						{#each { length: width }, i (i)}<option value={i}>{columnLabel(i)}</option>{/each}
					</select>
				</label>
				<label>
					<span class="label">Título</span>
					<select bind:value={title} disabled={busy} onchange={stale}>
						<option value={null}>Sin título</option>
						{#each { length: width }, i (i)}<option value={i}>{columnLabel(i)}</option>{/each}
					</select>
				</label>
				<button disabled={busy || code === null || price === null} onclick={check}>
					Ver cambios
				</button>
			</div>
			<div class="sample">
				<table>
					<caption class="label">Así empieza el archivo</caption>
					<thead>
						<tr>
							{#each { length: width }, i (i)}<th>{columnName(i)}</th>{/each}
						</tr>
					</thead>
					<tbody>
						{#each sample as r, y (y)}
							<tr>
								{#each { length: width }, i (i)}
									<td class:selected={i === code || i === price}>{r[i] ?? ''}</td>
								{/each}
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		{/if}
	{/if}

	{#if preview && !applied}
		<h2>
			<span>{count(preview.lines.length, 'precio cambia', 'precios cambian')}</span>
			<span class="muted">
				{count(preview.unchanged, 'ya tiene ese precio', 'ya tienen ese precio')}{byHand.length
					? ` · ${byHand.length} para cargar a mano, abajo`
					: ''}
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
			<div class="apply">
				<span class="muted">Se puede deshacer en Historial (F6).</span>
				<button class="primary" disabled={busy || !chosen.length} onclick={apply}>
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
	.head {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: 12px;
	}
	.head a {
		color: inherit;
	}
	.intro {
		margin: 0 0 12px;
		max-width: 70ch;
	}
	.file {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 6px 18px;
	}
	.file .name {
		overflow-wrap: anywhere;
	}
	.file .other {
		margin-left: auto;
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
	.cols select {
		max-width: 260px;
	}
	.sample {
		overflow-x: auto;
	}
	.sample caption {
		text-align: left;
		padding: 6px 0 2px;
	}
	.sample td {
		max-width: 320px;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.sample td.selected {
		background: var(--yellow-tint);
	}
	/* A list can be hundreds of rows long: keep the button in reach. */
	.apply {
		position: sticky;
		bottom: -16px;
		display: flex;
		align-items: center;
		justify-content: flex-end;
		gap: 12px;
		padding: 8px 0 16px;
		background: var(--paper);
		border-top: 1px solid var(--ink);
	}
	.apply button {
		font-size: 18px;
		padding: 8px 18px;
	}
	tr.skipped td {
		color: var(--muted);
		text-decoration: line-through;
	}
	.warn {
		margin-right: 6px;
	}
</style>
