<script lang="ts">
	import { api, localTime, type ManualMovement } from '#lib/api.ts';
	import { reasonLabel } from '#lib/labels.ts';

	let movements = $state.raw<ManualMovement[]>([]);
	let confirming = $state<number | null>(null);
	let error = $state('');
	let notice = $state('');

	async function load() {
		try {
			movements = await api.stockHistory();
		} catch (e) {
			error = String(e);
		}
	}
	load();

	async function undo(id: number) {
		confirming = null;
		error = notice = '';
		try {
			const p = await api.undoStockMovement(id);
			notice = `Movimiento #${id} deshecho. "${p.title}" queda con ${p.stock_qty} en stock.`;
		} catch (e) {
			error = String(e);
		}
		await load();
	}
</script>

{#if error}<p class="error" role="alert">{error}</p>{/if}
{#if notice}<p class="ok" role="status">{notice}</p>{/if}
<table>
	<thead>
		<tr>
			<th class="num">#</th><th>Fecha</th><th>Producto</th><th>Motivo</th><th class="num">
				Cantidad
			</th><th>Nota</th><th></th>
		</tr>
	</thead>
	<tbody>
		{#each movements as m (m.id)}
			<tr class:undone={m.undone}>
				<td class="num code">{m.id}</td>
				<td>{localTime(m.created_at, true)}</td>
				<td>{m.title}</td>
				<td>{reasonLabel(m.reason)}</td>
				<td class="num">{m.qty_delta > 0 ? '+' : ''}{m.qty_delta}</td>
				<td>{m.note ?? ''}</td>
				<td class="num actions">
					{#if m.undone}
						<span class="stamp">Deshecho</span>
					{:else if confirming === m.id}
						<button class="danger small" onclick={() => undo(m.id)}>Sí, deshacer</button>
						<button class="secondary small" onclick={() => (confirming = null)}>No</button>
					{:else}
						<button class="secondary small" onclick={() => (confirming = m.id)}>Deshacer</button>
					{/if}
				</td>
			</tr>
		{:else}
			<tr>
				<td colspan="7" class="empty">
					Todavía no hay cambios de stock hechos a mano. Las ventas están en su sección.
				</td>
			</tr>
		{/each}
	</tbody>
</table>
