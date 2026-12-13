<script lang="ts">
	import { api, localTime, today, type Sale } from '#lib/api.ts';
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

<h1>Sales</h1>
{#if error}<p class="error" role="alert">{error}</p>{/if}
<div class="row">
	<input type="date" bind:value={day} aria-label="Day" />
	<span><b>{completed.length}</b> sales, total <b>{formatCents(dayTotal)}</b></span>
</div>

<table>
	<thead>
		<tr>
			<th>#</th><th>Time</th><th>Items</th><th>Payment</th><th class="num">Total</th><th></th>
		</tr>
	</thead>
	<tbody>
		{#each sales as s (s.id)}
			<tr class:voided={s.status === 'voided'}>
				<td>{s.id}</td>
				<td>{localTime(s.created_at)}</td>
				<td>{s.items.map((i) => `${i.qty} × ${i.title}`).join(', ')}</td>
				<td>{s.payment_method}</td>
				<td class="num">{formatCents(s.total_cents)}</td>
				<td>
					{#if s.status === 'voided'}
						voided
					{:else if confirming === s.id}
						<button class="danger" onclick={() => voidSale(s.id)}>Yes, void</button>
						<button class="secondary" onclick={() => (confirming = null)}>No</button>
					{:else}
						<button class="secondary" onclick={() => (confirming = s.id)}>Void</button>
					{/if}
				</td>
			</tr>
		{:else}
			<tr><td colspan="6" class="muted">No sales this day.</td></tr>
		{/each}
	</tbody>
</table>

<style>
	.row {
		margin-bottom: 6px;
		gap: 16px;
	}
	tr.voided td {
		color: var(--muted);
		text-decoration: line-through;
	}
</style>
