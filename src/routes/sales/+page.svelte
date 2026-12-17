<script lang="ts">
	import { api, loadedLater, localTime, today, type Sale } from '#lib/api.ts';
	import { paymentLabels } from '#lib/labels.ts';
	import { formatCents } from '#lib/money.ts';

	let day = $state(today());
	let sales = $state<Sale[]>([]);
	let confirming = $state<number | null>(null);
	let error = $state('');

	const completed = $derived(sales.filter((s) => s.status === 'completed'));
	const dayTotal = $derived(completed.reduce((t, s) => t + s.total_cents, 0));

	async function load() {
		try {
			sales = await api.salesForDay(day);
			error = '';
		} catch (e) {
			error = String(e);
		}
	}

	$effect(() => {
		void day;
		load();
	});

	async function voidSale(id: number) {
		try {
			await api.voidSale(id);
			confirming = null;
			await load();
		} catch (e) {
			error = String(e);
		}
	}
</script>

<div class="page">
	<h1>Ventas</h1>
	{#if error}<p class="error" role="alert">{error}</p>{/if}
	<div class="summary">
		<label class="day">
			<span class="label">Día</span>
			<input type="date" bind:value={day} />
		</label>
		<div class="fig">
			<span class="label">Ventas</span>
			<strong>{completed.length}</strong>
		</div>
		<div class="fig total">
			<span class="label">Total del día</span>
			<strong>{formatCents(dayTotal)}</strong>
		</div>
	</div>

	<table>
		<thead>
			<tr>
				<th class="num">#</th><th>Hora</th><th>Productos</th><th>Pago</th><th class="num">
					Total
				</th><th></th>
			</tr>
		</thead>
		<tbody>
			<!-- Sales still in the queue have no number yet (id 0): keyed by their place. -->
			{#each sales as s, i (s.pending ? `p${i}` : s.id)}
				<tr class:voided={s.status === 'voided'}>
					<td class="num code id">{s.pending ? '' : s.id}</td>
					<td>
						{#if loadedLater(s)}
							<span class="muted">Cargada el {loadedLater(s)}</span>
						{:else}
							{localTime(s.sold_at)}
						{/if}
					</td>
					<td>{s.items.map((i) => `${i.qty} × ${i.title}`).join(', ')}</td>
					<td>{paymentLabels[s.payment_method]}</td>
					<td class="num">{formatCents(s.total_cents)}</td>
					<td class="num actions">
						{#if s.pending}
							<span class="stamp">Por enviar</span>
						{:else if s.status === 'voided'}
							<span class="stamp">Anulada</span>
						{:else if confirming === s.id}
							<button class="danger small" onclick={() => voidSale(s.id)}>Sí, anular</button>
							<button class="secondary small" onclick={() => (confirming = null)}>No</button>
						{:else}
							<button class="secondary small" onclick={() => (confirming = s.id)}>Anular</button>
						{/if}
					</td>
				</tr>
			{:else}
				<tr><td colspan="6" class="empty">No hay ventas este día.</td></tr>
			{/each}
		</tbody>
	</table>
</div>

<style>
	.page {
		padding: 16px 20px;
	}
	.summary {
		display: flex;
		align-items: stretch;
		border: 2px solid var(--ink);
		margin-bottom: 14px;
	}
	.day,
	.fig {
		display: flex;
		flex-direction: column;
		justify-content: center;
		gap: 2px;
		padding: 8px 16px;
		border-left: 1px solid var(--ink);
	}
	.day {
		border-left: 0;
	}
	.fig strong {
		font-family: var(--display);
		font-size: 28px;
		line-height: 1.1;
	}
	.fig.total {
		margin-left: auto;
		background: var(--ink);
		color: var(--yellow);
		text-align: right;
		min-width: 220px;
	}
	.fig.total .label {
		color: var(--yellow);
	}
	.actions,
	.id {
		width: 1%;
	}
	.actions button + button {
		margin-left: 4px;
	}
	tr.voided td {
		color: var(--muted);
		text-decoration: line-through;
	}
	tr.voided td.actions {
		text-decoration: none;
	}
	.stamp {
		font-family: var(--display);
		font-weight: 700;
		text-transform: uppercase;
		color: var(--danger);
		background: var(--danger-tint);
		border: 1px dashed var(--danger);
		padding: 1px 8px;
		white-space: nowrap;
	}
</style>
