<script lang="ts">
	import { api, loadedLater, localTime, today, type Sale, type SaleReturn } from '#lib/api.ts';
	import { paymentLabels, paymentText } from '#lib/labels.ts';
	import { formatCents } from '#lib/money.ts';
	import ReturnForm from '#lib/ReturnForm.svelte';
	import { dayTotals, exchangeMethods, fullyReturned, itemsText } from '#lib/returns.ts';

	let day = $state(today());
	let sales = $state<Sale[]>([]);
	let returns = $state<SaleReturn[]>([]);
	let returning = $state<number | null>(null);
	/** The open form is an exchange, not a return (rule 31). */
	let exchanging = $state(false);
	let notice = $state('');
	let confirming = $state<number | null>(null);
	let error = $state('');

	const completed = $derived(sales.filter((s) => s.status === 'completed'));
	const money = $derived(dayTotals(sales, returns));

	async function load() {
		try {
			[sales, returns] = await Promise.all([api.salesForDay(day), api.returnsForDay(day)]);
			error = '';
		} catch (e) {
			error = String(e);
		}
	}

	$effect(() => {
		void day;
		returning = null;
		notice = '';
		load();
	});

	function openForm(id: number, exchange: boolean) {
		returning = id;
		exchanging = exchange;
		notice = '';
	}

	async function voidSale(id: number) {
		notice = '';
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
	{#if notice}<p class="ok" role="status">{notice}</p>{/if}
	<div class="summary">
		<label class="day">
			<span class="label">Día</span>
			<input type="date" bind:value={day} />
		</label>
		<div class="fig">
			<span class="label">Ventas</span>
			<strong>{completed.length}</strong>
		</div>
		{#if money.web}
			<div class="fig">
				<span class="label">Web (ya pagado)</span>
				<strong>{formatCents(money.web)}</strong>
			</div>
		{/if}
		{#if returns.length}
			<div class="fig">
				<span class="label">Devoluciones</span>
				<strong>−{formatCents(money.returned)}</strong>
			</div>
		{/if}
		<div class="fig total">
			<span class="label">Total del día</span>
			<strong>{formatCents(money.total)}</strong>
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
							<button class="danger small" onclick={() => voidSale(s.id)}>Sí, anular</button>
							<button class="secondary small" onclick={() => (confirming = null)}>No</button>
						{:else}
							<button class="secondary small" onclick={() => openForm(s.id, false)}>
								Devolver
							</button>
							{#if exchangeMethods(s).length}
								<button class="secondary small" onclick={() => openForm(s.id, true)}>
									Cambiar
								</button>
							{/if}
							<button class="secondary small" onclick={() => (confirming = s.id)}>Anular</button>
						{/if}
					</td>
				</tr>
				{#if returning === s.id}
					<tr>
						<td colspan="6">
							{#key exchanging}
								<ReturnForm
									sale={s}
									exchange={exchanging}
									ondone={(made) => {
										returning = null;
										if (made) notice = `Cambio guardado como venta #${made.id}.`;
										load();
									}}
									oncancel={() => (returning = null)}
								/>
							{/key}
						</td>
					</tr>
				{/if}
			{:else}
				<tr><td colspan="6" class="empty">No hay ventas este día.</td></tr>
			{/each}
		</tbody>
	</table>

	{#if returns.length}
		<h2>Devoluciones del día</h2>
		<table>
			<thead>
				<tr>
					<th>Hora</th><th>Venta</th><th>Productos</th><th>Medio</th><th class="num">Devuelto</th>
				</tr>
			</thead>
			<tbody>
				{#each returns as r (r.id)}
					<tr>
						<td>{localTime(r.created_at)}</td>
						<td class="code">#{r.sale_id}</td>
						<td>{r.items.map((i) => `${i.qty} × ${i.title}`).join(', ')}</td>
						<td>{paymentLabels[r.payment_method]}</td>
						<td class="num">−{formatCents(r.total_cents)}</td>
					</tr>
				{/each}
			</tbody>
		</table>
	{/if}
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
		white-space: nowrap;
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
