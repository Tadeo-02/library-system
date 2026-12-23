<script lang="ts">
	import { api, today, type MonthSales } from '#lib/api.ts';
	import BestSellers from '#lib/BestSellers.svelte';
	import { formatCents } from '#lib/money.ts';
	import { session } from '#lib/session.svelte.ts';
	import { monthKey, monthName, monthsToShow, yearTotals } from '#lib/reports.ts';

	let day = $state(today());
	const thisYear = $derived(Number(day.slice(0, 4)));
	let year = $state(Number(today().slice(0, 4)));
	/** The months on screen, and the year they are from. */
	let report = $state<{ year: number; months: MonthSales[] } | null>(null);
	/** The period of the best sellers: a month, or the whole year. */
	let picked = $state<{ month: number | null } | null>(null);
	let error = $state('');

	const months = $derived(report ? monthsToShow(report.months, report.year, day) : []);
	const totals = $derived(yearTotals(months));

	async function load(wanted: number) {
		try {
			const loaded = await api.salesByMonth(wanted);
			// The year may have changed again while this one loaded.
			if (wanted !== year) return;
			report = { year: wanted, months: loaded };
			error = '';
		} catch (e) {
			if (wanted !== year) return;
			report = null;
			error = String(e);
		}
	}

	$effect(() => {
		// The lock screen only hides this page: opening the session again may be on another day.
		if (session.locked) return;
		day = today();
		load(year);
	});

	function go(by: number) {
		year += by;
		picked = null;
	}

	const minus = (cents: number) => (cents ? `−${formatCents(cents)}` : formatCents(0));
</script>

<div class="page">
	<h1>Reportes</h1>
	{#if error}<p class="error" role="alert">{error}</p>{/if}
	<div class="row year">
		<span class="label">Ventas por mes</span>
		<button class="secondary" aria-label="Año anterior" onclick={() => go(-1)}>‹</button>
		<strong aria-live="polite">{year}</strong>
		<button
			class="secondary"
			aria-label="Año siguiente"
			disabled={year >= thisYear}
			onclick={() => go(1)}
		>
			›
		</button>
	</div>

	{#if report}
		<table>
			<thead>
				<tr>
					<th>Mes</th><th class="num">Ventas</th><th class="num">Devoluciones</th>
					<th class="num">Web (ya pagado)</th><th class="num">Total</th>
				</tr>
			</thead>
			<tbody>
				{#each months as m (m.month)}
					<tr
						class="clickable"
						class:selected={picked?.month === m.month}
						onclick={() => (picked = { month: m.month })}
					>
						<td>
							<button class="pick" aria-pressed={picked?.month === m.month}>
								{monthName(m.month)}
							</button>
							{#if monthKey(report.year, m.month) === day.slice(0, 7)}
								<span class="muted">· en curso</span>
							{/if}
						</td>
						<td class="num">{m.sales.toLocaleString('es-AR')}</td>
						<td class="num">{minus(m.returned_cents)}</td>
						<td class="num">{formatCents(m.web_cents)}</td>
						<td class="num">{formatCents(m.total_cents)}</td>
					</tr>
				{/each}
			</tbody>
			<tfoot>
				<tr class:selected={picked?.month === null} onclick={() => (picked = { month: null })}>
					<td>
						<button class="pick" aria-pressed={picked?.month === null}>Total {report.year}</button>
					</td>
					<td class="num">{totals.sales.toLocaleString('es-AR')}</td>
					<td class="num">{minus(totals.returned_cents)}</td>
					<td class="num">{formatCents(totals.web_cents)}</td>
					<td class="num">{formatCents(totals.total_cents)}</td>
				</tr>
			</tfoot>
		</table>
		<p class="muted">
			El total ya tiene restadas las devoluciones e incluye lo pagado en la web. Un mes pasado puede
			cambiar si se anula una venta o se carga una feria de ese mes.
		</p>
		{#if picked}
			<BestSellers year={report.year} month={picked.month} />
		{:else}
			<p>Tocar un mes, o el total del año, para ver los más vendidos.</p>
		{/if}
	{/if}
</div>

<style>
	.page {
		padding: 16px 20px;
	}
	.year {
		margin-bottom: 14px;
	}
	.year .label {
		margin-right: 8px;
	}
	.year strong {
		font-family: var(--display);
		font-size: 22px;
		min-width: 3em;
		text-align: center;
	}
	/* The row is the control; the button is for the keyboard. */
	.pick,
	.pick:hover {
		min-height: 0;
		padding: 0;
		border: 0;
		background: none;
		color: inherit;
		font: inherit;
		text-transform: none;
		letter-spacing: 0;
	}
	tfoot tr {
		cursor: pointer;
	}
	tfoot tr:hover td {
		background: var(--hover);
	}
	tfoot tr.selected td {
		background: var(--yellow-tint);
	}
	tfoot td {
		border-top: 2px solid var(--ink);
		border-bottom: 0;
		font-weight: 700;
	}
</style>
