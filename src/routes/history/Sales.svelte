<script lang="ts">
	import { api, loadedLater, localDay, localTime, type Sale } from '#lib/api.ts';
	import { paymentText } from '#lib/labels.ts';
	import { formatCents } from '#lib/money.ts';
	import ReturnForm from '#lib/ReturnForm.svelte';
	import { fullyReturned, itemsText } from '#lib/returns.ts';

	let sales = $state.raw<Sale[]>([]);
	let confirming = $state<number | null>(null);
	let returning = $state<number | null>(null);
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

	async function returned(id: number) {
		returning = null;
		error = '';
		notice = `Devolución de la venta #${id} guardada.`;
		await load();
	}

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
		<!-- Sales still in the queue have no number yet (id 0): keyed by their place. -->
		{#each sales as s, i (s.pending ? `p${i}` : s.id)}
			<tr class:undone={s.status === 'voided'}>
				<td class="num code">{s.pending ? '' : s.id}</td>
				<td>
					{#if loadedLater(s)}
						{localDay(s.sold_at).split('-').reverse().join('/')}
						<span class="muted">· Cargada el {loadedLater(s)}</span>
					{:else}
						{localTime(s.sold_at, true)}
					{/if}
				</td>
				<td>
					{itemsText(s)}
					{#if s.exchange_of}
						<span class="muted">· Cambio de la venta #{s.exchange_of}</span>
					{/if}
				</td>
				<td>{paymentText(s)}</td>
				<td class="num">{formatCents(s.total_cents)}</td>
				<td class="num actions">
					{#if s.pending}
						<span class="stamp">Por enviar</span>
					{:else if s.status === 'voided'}
						<span class="stamp">Anulada</span>
					{:else if fullyReturned(s)}
						<span class="stamp">Devuelta</span>
					{:else if confirming === s.id}
						<button class="danger small" onclick={() => undo(s.id)}>Sí, anular</button>
						<button class="secondary small" onclick={() => (confirming = null)}>No</button>
					{:else}
						<button class="secondary small" onclick={() => (returning = s.id)}>Devolver</button>
						<button class="secondary small" onclick={() => (confirming = s.id)}>Anular</button>
					{/if}
				</td>
			</tr>
			{#if returning === s.id}
				<tr>
					<td colspan="6">
						<ReturnForm
							sale={s}
							ondone={() => returned(s.id)}
							oncancel={() => (returning = null)}
						/>
					</td>
				</tr>
			{/if}
		{:else}
			<tr><td colspan="6" class="empty">Todavía no hay ventas.</td></tr>
		{/each}
	</tbody>
</table>
