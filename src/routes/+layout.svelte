<script lang="ts">
	import '../app.css';
	import favicon from '#lib/assets/favicon.svg';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	const tabs = [
		{ path: '/', label: 'Sale', key: 'F1' },
		{ path: '/catalog', label: 'Catalog', key: 'F2' },
		{ path: '/prices', label: 'Bulk prices', key: 'F3' },
		{ path: '/sales', label: 'Sales', key: 'F4' }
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

<nav>
	<strong>Library System</strong>
	{#each tabs as t (t.path)}
		<a href={resolve(t.path)} aria-current={page.url.pathname === t.path ? 'page' : undefined}>
			{t.label} <kbd>{t.key}</kbd>
		</a>
	{/each}
</nav>

<main>
	{@render children()}
</main>

<style>
	nav {
		display: flex;
		align-items: stretch;
		background: var(--ink);
		color: #fff;
	}
	nav strong {
		padding: 6px 12px;
	}
	nav a {
		padding: 6px 12px;
		color: #ddd;
		text-decoration: none;
		border-left: 1px solid #333;
	}
	nav a[aria-current='page'] {
		background: var(--bg);
		color: var(--ink);
	}
	kbd {
		font-size: 11px;
		opacity: 0.7;
	}
	main {
		padding: 10px;
	}
</style>
