<script lang="ts">
	import { api, localTime, type ConnectionStatus, type ProblemSale } from '#lib/api.ts';
	import { count, paymentLabels } from '#lib/labels.ts';
	import { formatCents } from '#lib/money.ts';
	import { newPasswordError } from '#lib/lock.ts';
	import { session } from '#lib/session.svelte.ts';

	// Online mode on this PC (decision 0009). Off by default: Local works as always.
	let status = $state<ConnectionStatus | null>(null);
	let problems = $state.raw<ProblemSale[]>([]);
	let serverUrl = $state('');
	let deviceName = $state('');
	let code = $state('');
	let confirming = $state<'online' | 'local' | null>(null);
	let busy = $state(false);
	let error = $state('');
	let notice = $state('');

	async function load() {
		status = await api.connectionStatus();
		problems = status.problems ? await api.problemSales() : [];
		serverUrl ||= status.server_url ?? '';
		deviceName ||= status.device_name ?? '';
	}

	/** One action at a time, then show the state as it is now. */
	async function run(action: () => Promise<void>) {
		if (busy) return;
		busy = true;
		error = notice = '';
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
	$effect(() => {
		const timer = setInterval(() => load().catch(() => {}), 3000);
		return () => clearInterval(timer);
	});

	const pair = (e: SubmitEvent) => {
		e.preventDefault();
		return run(async () => {
			await api.pairWithServer(serverUrl, deviceName, code);
			code = '';
			notice = 'PC emparejada. Sigue en modo Local hasta pasarla a En línea.';
		});
	};

	const goOnline = () =>
		run(async () => {
			confirming = null;
			await api.goOnline();
			notice =
				'Esta PC está en modo En línea. Sus datos anteriores quedaron en una copia de seguridad.';
		});

	const goLocal = () =>
		run(async () => {
			confirming = null;
			await api.goLocal();
			notice = 'Esta PC volvió a modo Local.';
		});

	// The app lock's password (docs/negocio/access.md, rule 7): needs the current one.
	let current = $state('');
	let newPassword = $state('');
	let again = $state('');
	// "Cerrar sesión" keeps this page as it is underneath: nothing typed or said here stays for the next person.
	$effect(() => {
		if (session.locked) current = newPassword = again = error = notice = '';
	});
	const changePassword = (e: SubmitEvent) => {
		e.preventDefault();
		return run(async () => {
			const wrong = newPasswordError(newPassword, again);
			if (wrong) throw wrong;
			await api.changePassword(current, newPassword);
			current = newPassword = again = '';
			notice = 'Contraseña cambiada.';
		});
	};

	const retry = (p: ProblemSale) =>
		run(async () => {
			await api.retryProblemSale(p.queue_id);
			notice = 'La venta se manda otra vez.';
		});
</script>

<div class="page">
	<h1>Conexión</h1>
	{#if error}<p class="error" role="alert">{error}</p>{/if}
	{#if notice}<p class="ok" role="status">{notice}</p>{/if}

	{#if status}
		<dl class="summary">
			<div>
				<dt class="label">Modo</dt>
				<dd>{status.online ? 'En línea' : 'Local'}</dd>
			</div>
			{#if status.online}
				<div>
					<dt class="label">Estado</dt>
					<dd class:bad={!status.connected || status.update_needed}>
						{status.update_needed
							? 'Actualizar la app'
							: status.connected
								? 'Conectada'
								: 'Sin conexión'}
					</dd>
				</div>
				<div>
					<dt class="label">Última sincronización</dt>
					<dd>{status.last_sync_at ? localTime(status.last_sync_at) : 'Todavía no'}</dd>
				</div>
				<div>
					<dt class="label">Por enviar</dt>
					<dd>{count(status.pending, 'venta', 'ventas')}</dd>
				</div>
			{/if}
			{#if status.paired}
				<div>
					<dt class="label">Esta PC</dt>
					<dd>{status.device_name}</dd>
				</div>
				<div class="server">
					<dt class="label">Servidor</dt>
					<dd class="code">{status.server_url}</dd>
				</div>
			{/if}
		</dl>

		{#if status.online && status.error && !status.update_needed}
			<p class="error">{status.error}</p>
		{/if}

		{#if problems.length}
			<h2>
				<span>Ventas con problema</span><span>{count(problems.length, 'venta', 'ventas')}</span>
			</h2>
			<p class="muted">
				El servidor no pudo guardarlas. No se borran: arreglar lo que dice el problema y mandarlas
				otra vez.
			</p>
			<table>
				<thead>
					<tr>
						<th>Fecha</th><th>Productos</th><th>Pago</th><th class="num">Total</th><th>Problema</th>
						<th></th>
					</tr>
				</thead>
				<tbody>
					{#each problems as p (p.queue_id)}
						<tr>
							<td>{localTime(p.sold_at, true)}</td>
							<td>{p.items.map((i) => `${i.qty} × ${i.title}`).join(', ')}</td>
							<td>{paymentLabels[p.payment_method]}</td>
							<td class="num">{formatCents(p.total_cents)}</td>
							<td class="warn">{p.problem}</td>
							<td class="num">
								<button class="secondary small" disabled={busy} onclick={() => retry(p)}>
									Mandar otra vez
								</button>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		{/if}

		{#if status.online && status.others.length}
			<h2>Otras PCs</h2>
			<table>
				<thead><tr><th>PC</th><th>Última sincronización</th></tr></thead>
				<tbody>
					{#each status.others as o, i (i)}
						<tr>
							<td>{o.name}</td>
							<td class:warn={o.stale}>
								{o.last_sync_at ? localTime(o.last_sync_at, true) : 'Nunca'}
								{o.stale ? '· puede tener ventas sin enviar' : ''}
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		{/if}

		{#if !status.online}
			<h2>Emparejar con el servidor</h2>
			<p class="muted">
				Quien administra el servidor da un código que vale 15 minutos y una sola vez.
			</p>
			<form class="pair" onsubmit={pair}>
				<label>
					<span class="label">Dirección del servidor</span>
					<input bind:value={serverUrl} placeholder="https://…" autocomplete="off" />
				</label>
				<label>
					<span class="label">Nombre de esta PC</span>
					<input bind:value={deviceName} placeholder="Mostrador" autocomplete="off" />
				</label>
				<label>
					<span class="label">Código</span>
					<input class="code" bind:value={code} placeholder="ABCD-EFGH" autocomplete="off" />
				</label>
				<button disabled={busy || !serverUrl.trim() || !deviceName.trim() || !code.trim()}>
					Emparejar
				</button>
			</form>

			{#if status.paired}
				<h2>Pasar a En línea</h2>
				<p>
					Los datos de esta PC se reemplazan por los del servidor. Antes se hace una copia de
					seguridad de los de ahora. Hace falta internet.
				</p>
				{#if confirming === 'online'}
					<button class="danger" disabled={busy} onclick={goOnline}>Sí, pasar a En línea</button>
					<button class="secondary" onclick={() => (confirming = null)}>No</button>
				{:else}
					<button onclick={() => (confirming = 'online')}>Pasar a En línea</button>
				{/if}
			{/if}
		{:else}
			<h2>Volver a modo Local</h2>
			<p>
				Esta PC deja de sincronizar y sigue con su copia como datos propios. Solo se puede con todas
				las ventas enviadas.
			</p>
			{#if confirming === 'local'}
				<button class="danger" disabled={busy} onclick={goLocal}>Sí, volver a Local</button>
				<button class="secondary" onclick={() => (confirming = null)}>No</button>
			{:else}
				<button class="secondary" onclick={() => (confirming = 'local')}>
					Volver a modo Local
				</button>
			{/if}
		{/if}
	{/if}

	<h2>Contraseña de esta PC</h2>
	<form class="pair" onsubmit={changePassword}>
		<label>
			<span class="label">Contraseña actual</span>
			<input type="password" bind:value={current} autocomplete="off" />
		</label>
		<label>
			<span class="label">Contraseña nueva</span>
			<input type="password" bind:value={newPassword} autocomplete="off" />
		</label>
		<label>
			<span class="label">Repetir la nueva</span>
			<input type="password" bind:value={again} autocomplete="off" />
		</label>
		<button disabled={busy || !current || !newPassword}>Cambiar contraseña</button>
	</form>
</div>

<style>
	.page {
		padding: 16px 20px;
		max-width: 1100px;
	}
	.summary {
		display: flex;
		flex-wrap: wrap;
		border: 2px solid var(--ink);
		margin: 0 0 14px;
	}
	.summary div {
		padding: 8px 16px;
		border-right: 1px solid var(--ink);
	}
	.summary dd {
		margin: 2px 0 0;
		font-weight: 700;
	}
	.summary .bad {
		color: var(--danger);
	}
	.pair {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		gap: 10px;
		margin-bottom: 14px;
	}
	.pair label {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}
</style>
