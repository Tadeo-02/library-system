<script lang="ts">
	import { api, localTime, type Sale } from '#lib/api.ts';
	import { paymentLabels } from '#lib/labels.ts';
	import { formatCents } from '#lib/money.ts';

	let sales = $state.raw<Sale[]>([]);
	let confirming = $state<number | null>(null);
	let error = $state('');
	let notice = $state('');

	async function load() {
		try {
			sales = await api.recentSales();
		} catch (e) {
			error = String(e);
		}
	}
	load();

	async function undo(id: number) {
		confirming = null;
		error = notice = '';
		try {
			await api.voidSale(id);
			notice = `Venta #${id} anulada. Los productos volvieron al stock.`;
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
			<th class="num">#</th><th>Fecha</th><th>Productos</th><th>Pago</th><th class="num">Total</th>
			<th></th>
		</tr>
	</thead>
	<tbody>
		{#each sales as s (s.id)}
			<tr class:undone={s.status === 'voided'}>
				<td class="num code">{s.id}</td>
				<td>{localTime(s.created_at, true)}</td>
				<td>{s.items.map((i) => `${i.qty} × ${i.title}`).join(', ')}</td>
				<td>{paymentLabels[s.payment_method]}</td>
				<td class="num">{formatCents(s.total_cents)}</td>
				<td class="num actions">
					{#if s.status === 'voided'}
						<span class="stamp">Anulada</span>
					{:else if confirming === s.id}
						<button class="danger small" onclick={() => undo(s.id)}>Sí, anular</button>
						<button class="secondary small" onclick={() => (confirming = null)}>No</button>
					{:else}
						<button class="secondary small" onclick={() => (confirming = s.id)}>Anular</button>
					{/if}
				</td>
			</tr>
		{:else}
			<tr><td colspan="6" class="empty">Todavía no hay ventas.</td></tr>
		{/each}
	</tbody>
</table>
