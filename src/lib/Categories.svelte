<script lang="ts">
	import { api, type ProductOptions, type Tag } from './api.ts';

	interface Props {
		options: ProductOptions | null;
		/** A category changed: reload the options. */
		onchange: () => Promise<void>;
	}
	let { options, onchange }: Props = $props();

	const categories = $derived(options?.tag_groups.find((g) => g.key === 'category')?.tags ?? []);
	let newName = $state('');
	let renaming = $state<number | null>(null);
	let name = $state('');
	let error = $state('');
	let notice = $state('');

	/** Save a change, reload the list and say what was done. True if it was saved. */
	async function run(change: () => Promise<unknown>, done: string): Promise<boolean> {
		error = notice = '';
		try {
			await change();
			await onchange();
			notice = done;
			return true;
		} catch (e) {
			error = String(e);
			return false;
		}
	}

	async function add(e: SubmitEvent) {
		e.preventDefault();
		const typed = newName.trim();
		if (!typed) return;
		const named = categories.filter((t) => t.name.toLowerCase() === typed.toLowerCase());
		const same = named.find((t) => t.active) ?? named[0];
		if (same?.active) {
			notice = '';
			error = `Ya hay una categoría "${same.name}".`;
			return;
		}
		const done = same ? `"${same.name}" está activa de nuevo.` : `Se agregó "${typed}".`;
		if (await run(() => api.createTag('category', typed), done)) newName = '';
	}

	function startRename(t: Tag) {
		renaming = t.id;
		name = t.name;
		error = notice = '';
	}

	async function rename(t: Tag) {
		if (await run(() => api.renameCategory(t.id, name), 'Nombre guardado.')) renaming = null;
	}

	function setActive(t: Tag, active: boolean) {
		const done = active ? `"${t.name}" está activa de nuevo.` : `"${t.name}" se dio de baja.`;
		return run(() => api.setCategoryActive(t.id, active), done);
	}

	function onkeydown(e: KeyboardEvent, t: Tag) {
		if (e.key === 'Enter') rename(t);
		else if (e.key === 'Escape') renaming = null;
	}
</script>

<h2>Categorías del merch</h2>
{#if error}<p class="error" role="alert">{error}</p>{/if}
{#if notice}<p class="ok" role="status">{notice}</p>{/if}
<p class="muted">
	Una categoría dada de baja no se puede elegir para productos nuevos. Los que ya la tienen no
	cambian.
</p>
<form class="row" onsubmit={add}>
	<input bind:value={newName} placeholder="Categoría nueva" aria-label="Categoría nueva" />
	<button>Agregar</button>
</form>
<table>
	<thead>
		<tr>
			<th>Categoría</th><th class="num">Productos</th>
			<th><span class="visually-hidden">Acciones</span></th>
		</tr>
	</thead>
	<tbody>
		{#each categories as t (t.id)}
			<tr>
				{#if renaming === t.id}
					<td colspan="2">
						<!-- svelte-ignore a11y_autofocus -->
						<input
							class="name"
							bind:value={name}
							onkeydown={(e) => onkeydown(e, t)}
							aria-label="Nombre nuevo de {t.name}"
							autofocus
						/>
					</td>
					<td class="num">
						<button class="small" onclick={() => rename(t)}>Guardar</button>
						<button class="secondary small" onclick={() => (renaming = null)}>Cancelar</button>
					</td>
				{:else}
					<td class:muted={!t.active}>{t.name}{t.active ? '' : ' (de baja)'}</td>
					<td class="num">{t.products}</td>
					<td class="num">
						<button
							class="secondary small"
							aria-label="Renombrar {t.name}"
							onclick={() => startRename(t)}
						>
							Renombrar
						</button>
						<button
							class="secondary small"
							aria-label="{t.active ? 'Dar de baja' : 'Activar'} {t.name}"
							onclick={() => setActive(t, !t.active)}
						>
							{t.active ? 'Dar de baja' : 'Activar'}
						</button>
					</td>
				{/if}
			</tr>
		{:else}
			<tr><td colspan="3" class="empty">Todavía no hay categorías.</td></tr>
		{/each}
	</tbody>
</table>

<style>
	h2 {
		margin-top: 0;
	}
	form {
		margin-bottom: 8px;
	}
	form input {
		flex: 1;
		min-width: 0;
	}
	.name {
		width: 100%;
	}
</style>
