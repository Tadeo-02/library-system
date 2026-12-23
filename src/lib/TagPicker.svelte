<script lang="ts">
	import { api, type TagGroup } from './api.ts';
	import { tagsToOffer } from './product.ts';

	interface Props {
		groups: TagGroup[];
		picked: number[];
		/** The tags the product was saved with. */
		saved: number[];
		/** A new tag was saved: reload the groups. */
		oncreate: () => Promise<void>;
	}
	let { groups, picked = $bindable(), saved, oncreate }: Props = $props();

	const NEW = 'new';
	let adding = $state<string | null>(null);
	let name = $state('');
	let error = $state('');

	function choose(group: string, e: Event & { currentTarget: HTMLSelectElement }) {
		const value = e.currentTarget.value;
		e.currentTarget.value = '';
		if (value === NEW) {
			adding = group;
			name = error = '';
		} else if (value) {
			picked = [...picked, Number(value)];
		}
	}

	async function create() {
		if (!adding || !name.trim()) return;
		try {
			const id = await api.createTag(adding, name);
			await oncreate();
			if (!picked.includes(id)) picked = [...picked, id];
			adding = null;
		} catch (e) {
			error = String(e);
		}
	}

	function onkeydown(e: KeyboardEvent) {
		if (e.key === 'Enter') {
			e.preventDefault(); // don't submit the product form
			create();
		} else if (e.key === 'Escape') adding = null;
	}
</script>

{#each groups as g (g.key)}
	<div class="group">
		<span class="label">{g.name}</span>
		<div class="tags">
			{#each g.tags.filter((t) => picked.includes(t.id)) as t (t.id)}
				<span class="tag">
					{t.name}
					<button
						type="button"
						class="secondary small"
						aria-label="Quitar {t.name}"
						onclick={() => (picked = picked.filter((id) => id !== t.id))}
					>
						×
					</button>
				</span>
			{/each}
			{#if adding === g.key}
				<!-- svelte-ignore a11y_autofocus -->
				<input bind:value={name} {onkeydown} aria-label="Etiqueta nueva de {g.name}" autofocus />
				<button type="button" class="small" onclick={create}>Agregar</button>
				<button type="button" class="secondary small" onclick={() => (adding = null)}>
					Cancelar
				</button>
				{#if error}<span class="warn">{error}</span>{/if}
			{:else}
				<select aria-label="Agregar etiqueta de {g.name}" onchange={(e) => choose(g.key, e)}>
					<option value="">Agregar…</option>
					{#each tagsToOffer(g.tags, picked, saved) as t (t.id)}
						<option value={t.id}>{t.name}</option>
					{/each}
					<option value={NEW}>Etiqueta nueva…</option>
				</select>
			{/if}
		</div>
	</div>
{/each}

<style>
	.group {
		display: grid;
		grid-template-columns: 8em minmax(0, 1fr);
		align-items: center;
	}
	.tags {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 6px 10px;
	}
	.tag {
		display: inline-flex;
		align-items: center;
		gap: 4px;
	}
	select {
		width: 8em;
	}
	input {
		flex: 1;
		min-width: 8em;
	}
</style>
