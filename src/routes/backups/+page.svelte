<script lang="ts">
	import { api, daysSince, localTime, type Backup, type BackupStatus } from '#lib/api.ts';
	import { formatSize } from '#lib/size.ts';

	let status = $state<BackupStatus | null>(null);
	let confirming = $state<string | null>(null);
	let busy = $state(false);
	let error = $state('');
	let warning = $state('');
	let notice = $state('');

	const newest = $derived(status?.items[0]);
	const keepChoices = $derived(
		[...new Set([7, 14, 30, 90, status?.settings.keep ?? 14])].sort((a, b) => a - b)
	);

	async function load() {
		status = await api.backupStatus();
	}

	/** Run one action at a time, then show the list as it is now. */
	async function run(action: () => Promise<void>) {
		if (busy) return;
		busy = true;
		error = warning = notice = '';
		try {
			await action();
		} catch (e) {
			error = String(e);
		}
		try {
			await load();
		} catch (e) {
			error ||= String(e);
		}
		busy = false;
	}

	run(async () => {});

	const backUp = () =>
		run(async () => {
			const made = await api.createBackup();
			notice = 'Copia hecha.';
			warning = made.extra_error ?? '';
		});

	const restore = (b: Backup) =>
		run(async () => {
			confirming = null;
			const safety = await api.restoreBackup(b);
			notice = `Volvieron los datos del ${localTime(b.created_at, true)}. Los datos anteriores quedaron guardados en ${safety.name}.`;
			warning = safety.extra_error ?? '';
		});

	const exportSheets = () =>
		run(async () => {
			const dir = await api.exportSheets();
			if (dir) notice = `Planillas guardadas en ${dir}.`;
		});

	/** Why the shop would lose data if this computer broke today. Null when all is well. */
	const risk = $derived.by(() => {
		if (!status) return null;
		const { extra_dir, extra_at } = status.settings;
		if (!extra_dir) return 'Todas las copias están en esta PC. Si se rompe, se pierde todo.';
		if (!extra_at) return 'La segunda carpeta todavía no tiene copias. Hacer una ahora.';
		const days = daysSince(extra_at);
		return days > 7
			? `La última copia en la segunda carpeta es de hace ${days} días. Conectarla y hacer una copia.`
			: null;
	});

	const pickFolder = () =>
		run(async () => {
			if (await api.pickBackupFolder())
				notice = 'Las copias nuevas también van a ir a esa carpeta.';
		});
</script>

<div class="page">
	<h1>Copias de seguridad</h1>
	{#if error}<p class="error" role="alert">{error}</p>{/if}
	{#if status?.auto_error}
		<p class="error" role="alert">Última copia automática: {status.auto_error}</p>
	{/if}
	{#if notice}<p class="ok" role="status">{notice}</p>{/if}
	{#if warning}<p class="error" role="alert">{warning}</p>{/if}

	{#if status}
		<div class="summary">
			<div class="fig">
				<span class="label">Última copia</span>
				<strong>{newest ? localTime(newest.created_at, true) : 'Ninguna'}</strong>
			</div>
			<label class="fig">
				<span class="label">Guardar las últimas</span>
				<select
					value={status.settings.keep}
					disabled={busy}
					onchange={(e) => {
						const keep = Number(e.currentTarget.value);
						run(() => api.setBackupKeep(keep));
					}}
				>
					{#each keepChoices as n (n)}<option value={n}>{n}</option>{/each}
				</select>
			</label>
			<div class="fig now">
				<button disabled={busy} onclick={backUp}>Hacer copia ahora</button>
			</div>
		</div>
		<p class="muted">
			La app hace copias sola: al abrirla y cada 2 horas si hubo cambios. Las guarda en
			<span class="path">{status.dir}</span>. Quedan las últimas {status.settings.keep} y también una
			por día de los últimos {status.settings.keep} días con copias.
		</p>

		<h2>Segunda carpeta</h2>
		{#if risk}<p class="error">{risk}</p>{/if}
		<div class="row">
			{#if status.settings.extra_dir}
				<span>Cada copia nueva también va a</span>
				<span class="path">{status.settings.extra_dir}</span>
				<button class="secondary small" disabled={busy} onclick={pickFolder}>Cambiar</button>
				<button
					class="secondary small"
					disabled={busy}
					onclick={() => run(() => api.clearBackupFolder())}
				>
					Dejar de copiar
				</button>
			{:else}
				<span class="muted">Elegir un pendrive o un disco externo.</span>
				<button class="secondary small" disabled={busy} onclick={pickFolder}>Elegir carpeta</button>
			{/if}
		</div>

		<h2>Planillas</h2>
		<div class="row">
			<span class="muted">
				Productos, ventas, stock y precios para abrir en Excel, sin esta app. Van a la segunda
				carpeta si está conectada.
			</span>
			<button class="secondary small" disabled={busy} onclick={exportSheets}>
				Exportar planillas
			</button>
		</div>

		<h2><span>Copias guardadas</span><span>{status.items.length}</span></h2>
		<table>
			<thead>
				<tr><th>Fecha</th><th class="num">Tamaño</th><th>Archivo</th><th></th></tr>
			</thead>
			<tbody>
				{#each status.items as b (b.name)}
					<tr>
						<td>{localTime(b.created_at, true)}</td>
						<td class="num">{formatSize(b.size)}</td>
						<td class="code">{b.name}{b.in_extra ? ' (solo en la segunda carpeta)' : ''}</td>
						<td class="num actions">
							{#if confirming === b.name}
								<span class="warn">¿Reemplazar todos los datos actuales?</span>
								<button class="danger small" disabled={busy} onclick={() => restore(b)}>
									Sí, restaurar
								</button>
								<button class="secondary small" onclick={() => (confirming = null)}>No</button>
							{:else}
								<button
									class="secondary small"
									disabled={busy}
									onclick={() => (confirming = b.name)}
								>
									Restaurar
								</button>
							{/if}
						</td>
					</tr>
				{:else}
					<tr><td colspan="4" class="empty">Todavía no hay copias.</td></tr>
				{/each}
			</tbody>
		</table>
	{/if}
</div>

<style>
	.page {
		padding: 16px 20px;
	}
	.summary {
		display: flex;
		align-items: stretch;
		border: 2px solid var(--ink);
		margin-bottom: 10px;
	}
	.fig {
		display: flex;
		flex-direction: column;
		justify-content: center;
		gap: 2px;
		padding: 8px 16px;
		border-left: 1px solid var(--ink);
	}
	.fig:first-child {
		border-left: 0;
	}
	.fig strong {
		font-family: var(--display);
		font-size: 28px;
		line-height: 1.1;
	}
	.now {
		margin-left: auto;
	}
	.path {
		font:
			13px ui-monospace,
			'DejaVu Sans Mono',
			monospace;
		overflow-wrap: anywhere;
	}
	p {
		margin: 0 0 10px;
	}
	.actions {
		width: 1%;
	}
	.actions > :global(* + *) {
		margin-left: 4px;
	}
</style>
