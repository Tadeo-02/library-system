<script lang="ts">
	import '../app.css';
	import favicon from '#lib/assets/favicon.svg';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	const today = new Date().toLocaleDateString('es-AR', {
		weekday: 'short',
		day: 'numeric',
		month: 'short'
	});

	const tabs = [
		{ path: '/', label: 'Vender', key: 'F1' },
		{ path: '/catalog', label: 'Catálogo', key: 'F2' },
		{ path: '/prices', label: 'Precios', key: 'F3' },
		{ path: '/sales', label: 'Ventas', key: 'F4' },
		{ path: '/backups', label: 'Copias', key: 'F5' },
		{ path: '/history', label: 'Historial', key: 'F6' }
	] as const;

	function onkeydown(e: KeyboardEvent) {
		const tab = tabs.find((t) => t.key === e.key);
		if (tab) {
			e.preventDefault();
			goto(resolve(tab.path));
		}
	}
</script>

<svelte:window {onkeydown} />

<svelte:head>
	<link rel="icon" href={favicon} />
	<title>Library System</title>
</svelte:head>

<div class="app">
	<nav>
		<strong>Library System</strong>
		{#each tabs as t (t.path)}
			<a href={resolve(t.path)} aria-current={page.url.pathname === t.path ? 'page' : undefined}>
				{t.label} <kbd>{t.key}</kbd>
			</a>
		{/each}
		<span class="today">{today}</span>
	</nav>

	<main>
		{@render children()}
	</main>
</div>

<style>
	.app {
		display: grid;
		grid-template-rows: 44px 1fr;
		height: 100vh;
	}
	nav {
		display: flex;
		align-items: stretch;
		background: var(--ink);
		color: var(--paper);
		font-family: var(--display);
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.02em;
	}
	nav strong {
		font-size: 18px;
		display: flex;
		align-items: center;
		padding: 0 20px;
	}
	nav a {
		font-size: 16px;
		display: flex;
		align-items: center;
		padding: 0 18px;
		color: var(--paper);
		text-decoration: none;
		border-left: 1px solid #3d3d3d;
	}
	nav a:hover {
		background: #2b2b2b;
	}
	nav a[aria-current='page'] {
		background: var(--yellow);
		color: var(--ink);
	}
	nav a:focus-visible {
		outline-color: var(--yellow);
		outline-offset: -4px;
	}
	.today {
		margin-left: auto;
		display: flex;
		align-items: center;
		padding: 0 18px;
		font: 13px system-ui;
		text-transform: none;
		letter-spacing: 0;
		color: #c4c4c4;
	}
	main {
		min-height: 0;
		overflow: auto;
	}
</style>
