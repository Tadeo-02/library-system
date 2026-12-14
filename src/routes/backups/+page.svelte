<script lang="ts">
	import { api, localTime, type Backup, type BackupStatus } from '#lib/api.ts';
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
			notice = 'Backup made.';
			warning = made.extra_error ?? '';
		});

	const restore = (b: Backup) =>
		run(async () => {
			confirming = null;
			const safety = await api.restoreBackup(b);
			notice = `Data from ${localTime(b.created_at, true)} is back. What you had before is saved as ${safety.name}.`;
			warning = safety.extra_error ?? '';
		});

	const pickFolder = () =>
		run(async () => {
			if (await api.pickBackupFolder()) notice = 'New backups will also be copied to that folder.';
		});
</script>

<div class="page">
	<h1>Backups</h1>
	{#if error}<p class="error" role="alert">{error}</p>{/if}
	{#if status?.daily_error}
		<p class="error" role="alert">Today's automatic backup had a problem: {status.daily_error}</p>
	{/if}
	{#if notice}<p class="ok" role="status">{notice}</p>{/if}
	{#if warning}<p class="error" role="alert">The backup was {warning}</p>{/if}

	{#if status}
		<div class="summary">
			<div class="fig">
				<span class="label">Last backup</span>
				<strong>{newest ? localTime(newest.created_at, true) : 'None yet'}</strong>
			</div>
			<label class="fig">
				<span class="label">Keep the newest</span>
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
				<button disabled={busy} onclick={backUp}>Back up now</button>
			</div>
		</div>
		<p class="muted">
			The app makes a backup by itself on the first start of each day, in
			<span class="path">{status.dir}</span>
		</p>

		<h2>Second folder</h2>
		<div class="row">
			{#if status.settings.extra_dir}
				<span>Each new backup is also copied to</span>
				<span class="path">{status.settings.extra_dir}</span>
				<button class="secondary small" disabled={busy} onclick={pickFolder}>Change</button>
				<button
					class="secondary small"
					disabled={busy}
					onclick={() => run(() => api.clearBackupFolder())}
				>
					Stop copying
				</button>
			{:else}
				<span class="muted">Pick a USB drive to keep copies if this PC breaks.</span>
				<button class="secondary small" disabled={busy} onclick={pickFolder}>Pick folder</button>
			{/if}
		</div>

		<h2><span>Saved backups</span><span>{status.items.length}</span></h2>
		<table>
			<thead>
				<tr><th>Date</th><th class="num">Size</th><th>File</th><th></th></tr>
			</thead>
			<tbody>
				{#each status.items as b (b.name)}
					<tr>
						<td>{localTime(b.created_at, true)}</td>
						<td class="num">{formatSize(b.size)}</td>
						<td class="code">{b.name}{b.in_extra ? ' (second folder only)' : ''}</td>
						<td class="num actions">
							{#if confirming === b.name}
								<span class="warn">Replace all current data?</span>
								<button class="danger small" disabled={busy} onclick={() => restore(b)}>
									Yes, restore
								</button>
								<button class="secondary small" onclick={() => (confirming = null)}>No</button>
							{:else}
								<button
									class="secondary small"
									disabled={busy}
									onclick={() => (confirming = b.name)}
								>
									Restore
								</button>
							{/if}
						</td>
					</tr>
				{:else}
					<tr><td colspan="4" class="empty">No backups yet.</td></tr>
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
