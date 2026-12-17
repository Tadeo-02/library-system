<script lang="ts">
	import '../app.css';
	import favicon from '#lib/assets/favicon.svg';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { api, type ConnectionStatus } from '#lib/api.ts';
	import { count } from '#lib/labels.ts';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	// Online mode: a small notice on top. Selling never waits for it.
	let status = $state<ConnectionStatus | null>(null);
	async function refresh() {
		status = await api.connectionStatus().catch(() => null);
	}
	refresh();
	$effect(() => {
		const timer = setInterval(refresh, 3000);
		return () => clearInterval(timer);
	});
	const notice = $derived.by(() => {
		if (!status?.online) return null;
		const parts: string[] = [];
		if (status.update_needed) parts.push('Hay que actualizar la app');
		else if (!status.connected) parts.push('Sin conexión');
		else if (status.error) parts.push(status.error);
		if (status.pending) parts.push(count(status.pending, 'venta por enviar', 'ventas por enviar'));
		if (status.problems)
			parts.push(count(status.problems, 'venta con problema', 'ventas con problema'));
		if (!parts.length) return null;
		return {
			text: parts.join(' · '),
			bad: status.update_needed || !status.connected || !!status.error || status.problems > 0
		};
	});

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
		{ path: '/history', label: 'Historial', key: 'F6' },
		{ path: '/connection', label: 'Conexión', key: 'F7' }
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

	<!-- Always there, so the grid keeps its three rows. -->
	<div role="status">
		{#if notice}
			<a class="notice" class:bad={notice.bad} href={resolve('/connection')}>{notice.text}</a>
		{/if}
	</div>

	<main>
		{@render children()}
	</main>
</div>

<style>
	.app {
		display: grid;
		grid-template-rows: 44px auto 1fr;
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
	.notice {
		display: block;
		padding: 4px 20px;
		border-bottom: 1px solid var(--ink);
		background: var(--yellow-tint);
		color: var(--ink);
		font-weight: 600;
		text-decoration: none;
	}
	.notice.bad {
		background: var(--danger-tint);
		color: var(--danger);
	}
	main {
		min-height: 0;
		overflow: auto;
	}
</style>
