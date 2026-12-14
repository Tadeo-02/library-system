<script lang="ts">
	import { api, localTime, type PriceBatch, type PriceUndoLine } from '#lib/api.ts';
	import { count, priceChangeLabel } from '#lib/labels.ts';
	import { formatCents } from '#lib/money.ts';

	// Drawing more would be slow on low-end PCs. Undoing covers them all.
	const SHOWN = 100;

	let batches = $state.raw<PriceBatch[]>([]);
	let open = $state<number | null>(null);
	let lines = $state.raw<PriceUndoLine[]>([]);
	let overwrite = $state(false);
	let busy = $state(false);
	let error = $state('');
	let notice = $state('');

	const changedAfter = $derived(lines.filter((l) => l.changed_after).length);
	const toUndo = $derived(overwrite ? lines.length : lines.length - changedAfter);

	async function load() {
		try {
			batches = await api.priceHistory();
		} catch (e) {
			error = String(e);
		}
	}
	load();

	async function show(id: number) {
		error = notice = '';
		overwrite = false;
		try {
			lines = await api.previewPriceUndo(id);
			open = id;
		} catch (e) {
			error = String(e);
		}
	}

	async function undo(id: number) {
		if (busy) return;
		busy = true;
		try {
			const { changed } = await api.undoPriceChange(id, overwrite);
			notice = `Cambio #${id} deshecho: ${changed === 1 ? 'volvió' : 'volvieron'} ${count(changed, 'precio', 'precios')}.`;
			open = null;
		} catch (e) {
			error = String(e);
		}
		await load();
		busy = false;
	}
</script>

{#if error}<p class="error" role="alert">{error}</p>{/if}
{#if notice}<p class="ok" role="status">{notice}</p>{/if}
<table>
	<thead>
		<tr>
			<th class="num">#</th><th>Fecha</th><th>Cambio</th><th>Nota</th><th class="num">Productos</th>
			<th></th>
		</tr>
	</thead>
	<tbody>
		{#each batches as b (b.id)}
			{@const undone = b.back === b.products}
			<tr class:undone class:selected={open === b.id}>
				<td class="num code">{b.id}</td>
				<td>{localTime(b.created_at, true)}</td>
				<td>{b.undoes ? `Deshace el #${b.undoes}` : priceChangeLabel(b.mode, b.value)}</td>
				<td>{b.note ?? ''}</td>
				<td class="num">{b.products.toLocaleString('es-AR')}</td>
				<td class="num actions">
					{#if undone}
						<span class="stamp">Deshecho</span>
					{:else if open !== b.id}
						<button class="secondary small" onclick={() => show(b.id)}>Deshacer</button>
					{/if}
				</td>
			</tr>
			{#if open === b.id}
				<tr>
					<td colspan="6" class="detail">
						<div class="row">
							<button class="danger" disabled={busy || !toUndo} onclick={() => undo(b.id)}>
								Deshacer {count(toUndo, 'precio', 'precios')}
							</button>
							<button class="secondary" onclick={() => (open = null)}>Cancelar</button>
							{#if changedAfter}
								<label>
									<input type="checkbox" bind:checked={overwrite} />
									Cambiar también {count(changedAfter, 'precio', 'precios')} que se
									{changedAfter === 1 ? 'modificó' : 'modificaron'} después
								</label>
							{/if}
						</div>
						<table>
							<thead>
								<tr>
									<th>Título</th><th></th><th class="num">Ahora</th><th class="num">Vuelve a</th>
								</tr>
							</thead>
							<tbody>
								{#each lines.slice(0, SHOWN) as l (l.product_id)}
									{@const stays = l.changed_after && !overwrite}
									<tr>
										<td>{l.title}</td>
										<td>
											{#if l.changed_after}<span class="warn">Cambió después</span>{/if}
										</td>
										<td class="num">{formatCents(l.current_price_cents)}</td>
										<td class="num">
											{#if stays}<span class="muted">No cambia</span>{:else}
												<b>{formatCents(l.old_price_cents)}</b>
											{/if}
										</td>
									</tr>
								{/each}
							</tbody>
						</table>
						{#if lines.length > SHOWN}
							<p class="muted">
								Se muestran {SHOWN} de {count(lines.length, 'producto', 'productos')}.
							</p>
						{/if}
					</td>
				</tr>
			{/if}
		{:else}
			<tr><td colspan="6" class="empty">Todavía no hay cambios masivos de precios.</td></tr>
		{/each}
	</tbody>
</table>

<style>
	.detail {
		padding: 10px 8px 14px 40px;
		border-bottom: 1px solid var(--ink);
	}
	.detail .row {
		gap: 10px;
		margin-bottom: 8px;
	}
	.detail p {
		margin: 8px 0 0;
	}
</style>
