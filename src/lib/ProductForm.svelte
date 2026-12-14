<script lang="ts">
	import type { Kind, ProductDetail, ProductFields, ProductOptions, Role } from './api.ts';
	import { parseCents } from './money.ts';
	import { editableContributors } from './product.ts';
	import TagPicker from './TagPicker.svelte';

	interface Props {
		initial?: ProductDetail | null;
		options: ProductOptions | null;
		submitLabel: string;
		onsubmit: (fields: ProductFields, initialStock: number) => void;
		onoptionschange: () => Promise<void>;
	}
	let { initial = null, options, submitLabel, onsubmit, onoptionschange }: Props = $props();

	const roles: { value: Role; label: string }[] = [
		{ value: 'author', label: 'Author' },
		{ value: 'writer', label: 'Writer' },
		{ value: 'artist', label: 'Artist' },
		{ value: 'colorist', label: 'Colorist' },
		{ value: 'cover', label: 'Cover' },
		{ value: 'translator', label: 'Translator' },
		{ value: 'other', label: 'Other' }
	];

	// Form state starts from `initial`; the parent remounts the form ({#key}) for another product.
	// svelte-ignore state_referenced_locally
	const start = initial;
	let kind = $state<Kind>(start?.kind ?? 'comic');
	let title = $state(start?.title ?? '');
	let isbn = $state(start?.isbn ?? '');
	let barcode = $state(start?.barcode ?? '');
	let publisher = $state(start?.publisher ?? '');
	let series = $state(start?.series ?? '');
	let issue = $state(start?.issue_number ?? '');
	let volume = $state(start?.volume ?? '');
	let total = $state<number | null>(start?.series_total ?? null);
	let people = $state(editableContributors(start?.contributors ?? [], start?.authors ?? null));
	let tagIds = $state<number[]>(start?.tag_ids ?? []);
	let edition = $state(start?.edition ?? '');
	let variant = $state(start?.variant ?? '');
	let format = $state(start?.format ?? '');
	let pages = $state<number | null>(start?.pages ?? null);
	let releaseDate = $state(start?.release_date ?? '');
	let preorder = $state(start?.is_preorder ?? false);
	let price = $state(start ? (start.price_cents / 100).toFixed(2) : '');
	let stock = $state('0');
	let error = $state('');

	function submit(e: SubmitEvent) {
		e.preventDefault();
		const cents = parseCents(price);
		if (cents === null) {
			error = 'Price is not a valid amount';
			return;
		}
		error = '';
		onsubmit(
			{
				kind,
				title,
				isbn,
				barcode,
				publisher,
				series,
				issue_number: issue,
				volume,
				series_total: total ?? null,
				contributors: $state.snapshot(people),
				tag_ids: $state.snapshot(tagIds),
				edition,
				variant,
				format,
				pages: pages ?? null,
				release_date: releaseDate,
				is_preorder: preorder,
				price_cents: cents
			},
			Number(stock) || 0
		);
	}
</script>

<form onsubmit={submit} class="grid">
	{#if error}<p class="error" role="alert">{error}</p>{/if}
	<label>
		<span class="label">Kind</span>
		<select bind:value={kind}>
			<option value="book">Book</option>
			<option value="comic">Comic</option>
			<option value="other">Other</option>
		</select>
	</label>
	<label><span class="label">Title</span> <input bind:value={title} required /></label>
	<label><span class="label">Price</span> <input class="num" bind:value={price} required /></label>
	{#if !start}
		<label>
			<span class="label">Initial stock</span>
			<input class="num" type="number" min="0" bind:value={stock} />
		</label>
	{/if}
	<label><span class="label">ISBN</span> <input bind:value={isbn} /></label>
	<label><span class="label">Barcode</span> <input bind:value={barcode} /></label>
	<label>
		<span class="label">Publisher</span>
		<input bind:value={publisher} list="publisher-names" autocomplete="off" />
	</label>
	<label>
		<span class="label">Series</span>
		<input bind:value={series} list="series-names" autocomplete="off" />
	</label>
	<div class="field">
		<span class="label">Number</span>
		<div class="numbers">
			<label><span class="label">Issue</span> <input bind:value={issue} /></label>
			<label><span class="label">Vol.</span> <input bind:value={volume} /></label>
			<label>
				<span class="label">Of</span> <input type="number" min="1" bind:value={total} />
			</label>
		</div>
	</div>

	<h3 class="label">Authors</h3>
	{#each people as person, i (person)}
		<div class="person">
			<input bind:value={person.name} placeholder="Name" aria-label="Author name" />
			<select bind:value={person.role} aria-label="Role">
				{#each roles as r (r.value)}<option value={r.value}>{r.label}</option>{/each}
			</select>
			<button
				type="button"
				class="secondary small"
				aria-label="Remove {person.name || 'author'}"
				onclick={() => people.splice(i, 1)}
			>
				×
			</button>
		</div>
	{/each}
	<div>
		<button
			type="button"
			class="secondary small"
			onclick={() => people.push({ name: '', role: 'author' })}
		>
			Add author
		</button>
	</div>

	<h3 class="label">Tags</h3>
	{#if options}
		<TagPicker groups={options.tag_groups} bind:picked={tagIds} oncreate={onoptionschange} />
	{/if}

	<h3 class="label">Edition</h3>
	<label><span class="label">Edition</span> <input bind:value={edition} /></label>
	<label><span class="label">Variant</span> <input bind:value={variant} /></label>
	<label><span class="label">Format</span> <input bind:value={format} /></label>
	<label>
		<span class="label">Pages</span>
		<input class="num" type="number" min="1" bind:value={pages} />
	</label>
	<label>
		<span class="label">Release date</span>
		<input type="date" bind:value={releaseDate} />
	</label>
	<label>
		<span class="label">Preorder</span>
		<input type="checkbox" bind:checked={preorder} />
	</label>
	<div class="actions"><button>{submitLabel}</button></div>

	<datalist id="publisher-names">
		{#each options?.publishers ?? [] as p (p.id)}<option value={p.name}></option>{/each}
	</datalist>
	<datalist id="series-names">
		{#each options?.series ?? [] as s (s)}<option value={s}></option>{/each}
	</datalist>
</form>

<style>
	.grid {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: 6px;
	}
	.grid > label,
	.field {
		display: grid;
		grid-template-columns: 8em minmax(0, 1fr);
		align-items: center;
	}
	label input.num {
		width: auto;
	}
	h3 {
		margin: 10px 0 0;
		padding-bottom: 2px;
		border-bottom: 1px solid var(--ink);
	}
	.numbers {
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
		gap: 6px;
	}
	.numbers label {
		display: flex;
		align-items: center;
		gap: 4px;
	}
	.numbers input {
		width: 100%;
		min-width: 0;
	}
	.person {
		display: grid;
		grid-template-columns: minmax(0, 1fr) 7.5em auto;
		gap: 6px;
		align-items: center;
	}
	/* Long form: keep the button in reach. */
	.actions {
		position: sticky;
		bottom: -16px;
		display: flex;
		justify-content: flex-end;
		padding: 8px 0 16px;
		background: var(--paper);
		border-top: 1px solid var(--ink);
	}
</style>
