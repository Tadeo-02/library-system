<script lang="ts">
	import type { Kind, ProductDetail, ProductFields, ProductOptions, Role } from './api.ts';
	import { kindLabels } from './labels.ts';
	import { markupPercent } from './cost.ts';
	import { centsToInput, parseCents } from './money.ts';
	import { editableContributors, MERCH_GROUPS } from './product.ts';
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
		{ value: 'author', label: 'Autor' },
		{ value: 'writer', label: 'Guionista' },
		{ value: 'artist', label: 'Dibujante' },
		{ value: 'colorist', label: 'Colorista' },
		{ value: 'cover', label: 'Portada' },
		{ value: 'translator', label: 'Traductor' },
		{ value: 'other', label: 'Otro' }
	];

	// Form state starts from `initial`; the parent remounts the form ({#key}) for another product.
	// svelte-ignore state_referenced_locally
	const start = initial;
	let kind = $state<Kind>(start?.kind ?? 'comic');
	let title = $state(start?.title ?? '');
	let sku = $state(start?.sku ?? '');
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
	let price = $state(start ? centsToInput(start.price_cents) : '');
	// Empty or $0 is "no cost" (prices rule 12).
	let cost = $state(start?.cost_cents ? centsToInput(start.cost_cents) : '');
	const markupText = $derived.by(() => {
		const c = cost.trim() ? parseCents(cost) : 0;
		if (c === 0) return 'Sin costo';
		const p = parseCents(price);
		const m = p === null || c === null ? null : markupPercent(p, c);
		return m === null ? '' : `Recargo ${m} %`;
	});
	let stock = $state('0');
	let error = $state('');

	// Merch needs fewer fields. It has no ISBN, no barcode and is never a preorder, so those are
	// sent empty. A book or comic can't become merch.
	const merch = $derived(kind === 'other');
	const lockedOutOfMerch = start !== null && start.kind !== 'other';
	// For merch the category comes first: it is the one that has to be filled in.
	const tagGroups = $derived(
		merch
			? MERCH_GROUPS.flatMap((key) => options?.tag_groups.find((g) => g.key === key) ?? [])
			: (options?.tag_groups.filter((g) => g.key !== 'category') ?? [])
	);
	const categoryIds = $derived(
		new Set(options?.tag_groups.find((g) => g.key === 'category')?.tags.map((t) => t.id))
	);

	function submit(e: SubmitEvent) {
		e.preventDefault();
		const cents = parseCents(price);
		if (cents === null) {
			error = 'El precio no es válido';
			return;
		}
		const costCents = cost.trim() ? parseCents(cost) : 0;
		if (costCents === null) {
			error = 'El costo no es válido. Dejarlo vacío si no se sabe';
			return;
		}
		if (merch && !tagIds.some((id) => categoryIds.has(id))) {
			error = 'Elegir una categoría: taza, remera, juguete…';
			return;
		}
		error = '';
		onsubmit(
			{
				kind,
				sku: sku.trim() || null,
				title,
				isbn: merch ? null : isbn,
				barcode: merch ? null : barcode,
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
				is_preorder: merch ? false : preorder,
				price_cents: cents,
				cost_cents: costCents
			},
			Number(stock) || 0
		);
	}
</script>

<form onsubmit={submit} class="grid">
	{#if error}<p class="error" role="alert">{error}</p>{/if}
	<label>
		<span class="label">Clase</span>
		<select bind:value={kind}>
			<option value="book">{kindLabels.book}</option>
			<option value="comic">{kindLabels.comic}</option>
			<option value="other" disabled={lockedOutOfMerch}>{kindLabels.other}</option>
		</select>
	</label>
	<label><span class="label">Título</span> <input bind:value={title} required /></label>
	<label><span class="label">Precio</span> <input class="num" bind:value={price} required /></label>
	<div class="field">
		<label for="product-cost" class="label">Costo</label>
		<span class="cost">
			<input id="product-cost" class="num" bind:value={cost} placeholder="Sin costo" />
			<span class="muted">{markupText}</span>
		</span>
	</div>
	{#if !start}
		<label>
			<span class="label">Stock inicial</span>
			<input class="num" type="number" min="0" bind:value={stock} />
		</label>
	{/if}
	<label>
		<span class="label">Código interno</span>
		<input
			class="num"
			bind:value={sku}
			inputmode="numeric"
			placeholder={start ? '' : 'Vacío: lo da la app'}
		/>
	</label>
	{#if !merch}
		<label><span class="label">ISBN</span> <input bind:value={isbn} /></label>
		<label><span class="label">Código barras</span> <input bind:value={barcode} /></label>
	{/if}
	{#if merch}
		<label>
			<span class="label">Variante</span>
			<input bind:value={variant} placeholder="talle, color, modelo" />
		</label>
		<h3 class="label">Categoría y etiquetas</h3>
		{#if options}
			<TagPicker
				groups={tagGroups}
				bind:picked={tagIds}
				saved={initial?.tag_ids ?? []}
				oncreate={onoptionschange}
			/>
		{/if}
	{:else}
		<label>
			<span class="label">Editorial</span>
			<input bind:value={publisher} list="publisher-names" autocomplete="off" />
		</label>
		<label>
			<span class="label">Serie</span>
			<input bind:value={series} list="series-names" autocomplete="off" />
		</label>
		<div class="field">
			<span class="label">Número</span>
			<div class="numbers">
				<label><span class="label">N.º</span> <input bind:value={issue} /></label>
				<label><span class="label">Vol.</span> <input bind:value={volume} /></label>
				<label>
					<span class="label">De</span> <input type="number" min="1" bind:value={total} />
				</label>
			</div>
		</div>

		<h3 class="label">Autores</h3>
		{#each people as person, i (person)}
			<div class="person">
				<input bind:value={person.name} placeholder="Nombre" aria-label="Nombre del autor" />
				<select bind:value={person.role} aria-label="Rol">
					{#each roles as r (r.value)}<option value={r.value}>{r.label}</option>{/each}
				</select>
				<button
					type="button"
					class="secondary small"
					aria-label="Quitar {person.name || 'autor'}"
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
				Agregar autor
			</button>
		</div>

		<h3 class="label">Etiquetas</h3>
		{#if options}
			<TagPicker
				groups={tagGroups}
				bind:picked={tagIds}
				saved={initial?.tag_ids ?? []}
				oncreate={onoptionschange}
			/>
		{/if}

		<h3 class="label">Edición</h3>
		<label><span class="label">Edición</span> <input bind:value={edition} /></label>
		<label><span class="label">Variante</span> <input bind:value={variant} /></label>
		<label><span class="label">Formato</span> <input bind:value={format} /></label>
		<label>
			<span class="label">Páginas</span>
			<input class="num" type="number" min="1" bind:value={pages} />
		</label>
		<label>
			<span class="label">Fecha de salida</span>
			<input type="date" bind:value={releaseDate} />
		</label>
		<label>
			<span class="label">Preventa</span>
			<input type="checkbox" bind:checked={preorder} />
		</label>
	{/if}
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
	label input.num,
	.cost input.num {
		width: auto;
	}
	.cost {
		display: flex;
		align-items: center;
		gap: 8px;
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
