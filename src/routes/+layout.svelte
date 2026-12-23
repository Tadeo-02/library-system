<script lang="ts">
	import '../app.css';
	import favicon from '#lib/assets/favicon.svg';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { api, type ConnectionStatus, type LockStatus } from '#lib/api.ts';
	import { count } from '#lib/labels.ts';
	import LockScreen from '#lib/LockScreen.svelte';
	import { session } from '#lib/session.svelte.ts';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	// The app lock (docs/negocio/access.md). The app opens locked. The screens only appear after the first
	// time the password is typed; "Cerrar sesión" hides them but keeps them as they are, cart included.
	let lock = $state<LockStatus | null>(null);
	let opened = $state(false);
	const locked = $derived(lock?.locked !== false);
	$effect(() => {
		session.locked = locked;
	});
	api
		.lockStatus()
		.then((s) => {
			lock = s;
			// A reload of the window while the session is open: show the screens again.
			if (!s.locked) unlocked();
		})
		.catch(() => (lock = { has_password: true, locked: true, wait_seconds: 0 }));

	// The version of the app on this PC, in the top left corner.
	let version = $state('');

	function unlocked() {
		lock = { has_password: true, locked: false, wait_seconds: 0 };
		opened = true;
		refresh();
		api
			.appInfo()
			.then((i) => (version = i.version))
			.catch(() => {});
	}

	async function closeSession() {
		await api.closeSession();
		lock = await api.lockStatus();
	}

	// Online mode: a small notice on top. Selling never waits for it.
	let status = $state<ConnectionStatus | null>(null);
	async function refresh() {
		if (locked) return;
		status = await api.connectionStatus().catch(() => null);
	}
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
		{ path: '/connection', label: 'Conexión', key: 'F7' },
		{ path: '/reports', label: 'Reportes', key: 'F8' }
	] as const;

	function onkeydown(e: KeyboardEvent) {
		if (locked) return;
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

{#if lock && locked}
	<LockScreen status={lock} ondone={unlocked} />
{/if}

{#if opened}
	<div class="app" hidden={locked} inert={locked}>
		<nav>
			<strong>
				Library System
				{#if version}<span class="version">v{version}</span>{/if}
			</strong>
			{#each tabs as t (t.path)}
				<a
					href={resolve(t.path)}
					aria-current={page.url.pathname === t.path ||
					(t.path !== '/' && page.url.pathname.startsWith(`${t.path}/`))
						? 'page'
						: undefined}
				>
					{t.label} <kbd>{t.key}</kbd>
				</a>
			{/each}
			<span class="today">{today}</span>
			<button class="close" onclick={closeSession}>Cerrar sesión</button>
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
{/if}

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
		line-height: 1.1;
		display: flex;
		flex-direction: column;
		justify-content: center;
		padding: 0 20px;
	}
	.version {
		font: 12px/1.1 system-ui;
		text-transform: none;
		letter-spacing: 0;
		color: #c4c4c4;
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
	.close {
		min-height: 0;
		border: 0;
		border-left: 1px solid #3d3d3d;
		font-size: 14px;
		padding: 0 18px;
	}
	.close:hover {
		background: #2b2b2b;
	}
	nav > * {
		white-space: nowrap;
	}
	/* Eight tabs have to fit from 1024 px, the smallest window. */
	@media (max-width: 1500px) {
		nav strong,
		nav a,
		.today,
		.close {
			padding: 0 10px;
		}
	}
	@media (max-width: 1279px) {
		nav strong {
			font-size: 15px;
		}
		nav a {
			font-size: 14px;
			padding: 0 5px;
		}
		.today {
			display: none;
		}
		.close {
			margin-left: auto;
		}
	}
	.app[hidden] {
		display: none;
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
