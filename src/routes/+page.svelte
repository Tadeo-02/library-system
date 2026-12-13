<script lang="ts">
	import { api, type AppInfo, type Kind, type Product } from '#lib/api.ts';
	import { formatCents, parseCents } from '#lib/money.ts';

	let info = $state<AppInfo | null>(null);
	let query = $state('');
	let results = $state<Product[]>([]);
	let error = $state('');

	let kind = $state<Kind>('book');
	let title = $state('');
	let isbn = $state('');
	let series = $state('');
	let issue = $state('');
	let price = $state('');
	let stock = $state('0');

	async function refresh() {
		try {
			info = await api.appInfo();
			results = await api.searchProducts(query);
			error = '';
		} catch (e) {
			error = String(e);
		}
	}

	async function add(event: SubmitEvent) {
		event.preventDefault();
		const cents = parseCents(price);
		if (cents === null) {
			error = 'Price is not a valid amount';
			return;
		}
		try {
			await api.createProduct({
				kind,
				title,
				isbn,
				series,
				issue_number: issue,
				price_cents: cents,
				initial_stock: Number(stock) || 0
			});
			title = isbn = series = issue = price = '';
			stock = '0';
			await refresh();
		} catch (e) {
			error = String(e);
		}
	}

	$effect(() => {
		void query;
		refresh();
	});
</script>

<header>
	<strong>Library System</strong>
	{#if info}<span>
			v{info.version} · schema {info.schema_version} · {info.product_count} products
		</span>{/if}
</header>

<main>
	{#if error}<p class="error" role="alert">{error}</p>{/if}

	<form onsubmit={add}>
		<select bind:value={kind} aria-label="Kind">
			<option value="book">Book</option>
			<option value="comic">Comic</option>
			<option value="other">Other</option>
		</select>
		<input bind:value={title} placeholder="Title" required />
		<input bind:value={isbn} placeholder="ISBN" />
		<input bind:value={series} placeholder="Series" />
		<input bind:value={issue} placeholder="Issue" size="5" />
		<input bind:value={price} placeholder="Price" size="8" required />
		<input bind:value={stock} placeholder="Stock" size="5" type="number" min="0" />
		<button>Add</button>
	</form>

	<input
		class="search"
		type="search"
		bind:value={query}
		placeholder="Search title, author, series, ISBN or barcode"
	/>

	<table>
		<thead>
			<tr>
				<th>Kind</th><th>Title</th><th>Series #</th><th>ISBN</th><th class="num">Price</th><th
					class="num"
				>
					Stock
				</th>
			</tr>
		</thead>
		<tbody>
			{#each results as p (p.id)}
				<tr>
					<td>{p.kind}</td>
					<td>{p.title}</td>
					<td>{p.series ?? ''} {p.issue_number ?? ''}</td>
					<td>{p.isbn ?? ''}</td>
					<td class="num">{formatCents(p.price_cents)}</td>
					<td class="num">{p.stock_qty}</td>
				</tr>
			{:else}
				<tr><td colspan="6">No products.</td></tr>
			{/each}
		</tbody>
	</table>
</main>

<style>
	header {
		display: flex;
		gap: 12px;
		align-items: baseline;
		padding: 6px 10px;
		background: var(--ink);
		color: #fff;
	}
	header span {
		color: #c8c8c8;
		font-size: 12px;
	}
	main {
		padding: 10px;
		display: grid;
		gap: 8px;
	}
	form {
		display: flex;
		flex-wrap: wrap;
		gap: 4px;
	}
	input[type='number'] {
		width: 6em;
	}
	.search {
		width: 100%;
	}
	.error {
		margin: 0;
		padding: 6px;
		border: 1px solid var(--danger);
		color: var(--danger);
		background: #fff;
	}
</style>
