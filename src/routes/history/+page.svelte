<script lang="ts">
	import Prices from './Prices.svelte';
	import Sales from './Sales.svelte';
	import Stock from './Stock.svelte';

	const sections = [
		{ name: 'Ventas', view: Sales },
		{ name: 'Precios', view: Prices },
		{ name: 'Stock', view: Stock }
	];
	let section = $state.raw(sections[0]);
</script>

<div class="page">
	<h1>Historial</h1>
	<div class="row">
		<div class="sections" role="group" aria-label="Sección">
			{#each sections as s (s.name)}
				<button class="secondary" aria-pressed={section === s} onclick={() => (section = s)}>
					{s.name}
				</button>
			{/each}
		</div>
		<span class="muted">
			Los últimos 50 de cada uno. Deshacer no borra nada: todo queda anotado.
		</span>
	</div>
	<section.view />
</div>

<style>
	.page {
		padding: 16px 20px;
	}
	.row {
		gap: 14px;
		margin-bottom: 12px;
	}
	.sections {
		display: flex;
	}
	.sections button + button {
		border-left: 0;
	}
	.sections button[aria-pressed='true'] {
		background: var(--ink);
		color: var(--yellow);
	}
	/* Shared by the three lists. */
	.page :global(.actions) {
		width: 1%;
	}
	.page :global(.actions button + button) {
		margin-left: 4px;
	}
	.page :global(tr.undone td:not(.actions)) {
		color: var(--muted);
		text-decoration: line-through;
	}
	.page :global(.stamp) {
		font-family: var(--display);
		font-weight: 700;
		text-transform: uppercase;
		color: var(--muted);
	}
</style>
