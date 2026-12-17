<script lang="ts">
	import { api, type LockStatus } from '#lib/api.ts';
	import { newPasswordError } from '#lib/lock.ts';

	// The app lock (docs/negocio/access.md). Covers the whole window until the password is typed.
	let { status, ondone }: { status: LockStatus; ondone: () => void } = $props();

	type Step = 'create' | 'enter' | 'recover' | 'code';
	// svelte-ignore state_referenced_locally
	let step = $state<Step>(status.has_password ? 'enter' : 'create');
	let password = $state('');
	let again = $state('');
	let code = $state('');
	/** The recovery code to write down, shown once. */
	let shownCode = $state('');
	let error = $state('');
	let busy = $state(false);
	// svelte-ignore state_referenced_locally
	let wait = $state(status.wait_seconds);

	$effect(() => {
		if (wait <= 0) return;
		const timer = setInterval(() => {
			wait = Math.max(0, wait - 1);
			// The message says to wait: once the wait is over it is old news.
			if (wait === 0) error = '';
		}, 1000);
		return () => clearInterval(timer);
	});

	function go(next: Step) {
		step = next;
		password = again = code = error = '';
	}

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		if (busy) return;
		if (step === 'create' || step === 'recover') {
			error = newPasswordError(password, again);
			if (error) return;
		}
		busy = true;
		error = '';
		try {
			if (step === 'enter') {
				await api.unlock(password);
				ondone();
			} else if (step === 'create') {
				shownCode = await api.createPassword(password);
				go('code');
			} else if (step === 'recover') {
				shownCode = await api.recoverPassword(code, password);
				go('code');
			}
		} catch (err) {
			error = String(err);
			password = '';
			wait = (await api.lockStatus().catch(() => status)).wait_seconds;
		}
		busy = false;
	}
</script>

<div class="lock">
	<form onsubmit={submit}>
		<strong class="brand">Library System</strong>

		{#if step === 'code'}
			<h1>Código de recuperación</h1>
			<p>
				Anotalo en un papel y guardalo en el local. Sirve para poner una contraseña nueva si se la
				olvidan. No se vuelve a mostrar.
			</p>
			<p class="shown code">{shownCode}</p>
			<button type="button" class="primary" onclick={ondone}>Ya lo anoté</button>
		{:else}
			<h1>
				{step === 'create'
					? 'Crear contraseña'
					: step === 'recover'
						? 'Me olvidé la contraseña'
						: 'Entrar'}
			</h1>
			{#if step === 'create'}
				<p>Es la contraseña de esta PC, la misma para todos. Al menos 6 caracteres.</p>
			{:else if step === 'recover'}
				<p>Escribí el código de recuperación que se anotó en papel y una contraseña nueva.</p>
				<label>
					<span class="label">Código de recuperación</span>
					<!-- svelte-ignore a11y_autofocus -->
					<input
						class="code"
						bind:value={code}
						placeholder="ABCD-EFGH-JKLM-NPQR"
						autocomplete="off"
						autofocus
					/>
				</label>
			{/if}
			<label>
				<span class="label">{step === 'enter' ? 'Contraseña' : 'Contraseña nueva'}</span>
				<!-- svelte-ignore a11y_autofocus -->
				<input
					type="password"
					bind:value={password}
					autocomplete="off"
					autofocus={step !== 'recover'}
				/>
			</label>
			{#if step !== 'enter'}
				<label>
					<span class="label">Repetir la contraseña</span>
					<input type="password" bind:value={again} autocomplete="off" />
				</label>
			{/if}
			{#if error}<p class="error" role="alert">{error}</p>{/if}
			{#if wait > 0}<p class="warn" role="status">Probar de nuevo en {wait} segundos.</p>{/if}
			<button class="primary" disabled={busy || wait > 0 || !password}>
				{step === 'enter' ? 'Entrar' : 'Guardar'}
			</button>
			{#if step === 'enter'}
				<button type="button" class="secondary small" onclick={() => go('recover')}>
					Me olvidé la contraseña
				</button>
			{:else if step === 'recover'}
				<button type="button" class="secondary small" onclick={() => go('enter')}>Volver</button>
			{/if}
		{/if}
	</form>
</div>

<style>
	.lock {
		position: fixed;
		inset: 0;
		display: flex;
		align-items: center;
		justify-content: center;
		background: var(--ink);
	}
	form {
		display: flex;
		flex-direction: column;
		gap: 10px;
		width: 380px;
		padding: 18px;
		background: var(--paper);
		border: 2px solid var(--yellow);
	}
	.brand {
		font-family: var(--display);
		font-size: 18px;
		text-transform: uppercase;
	}
	h1 {
		margin: 0;
	}
	p {
		margin: 0;
	}
	label {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}
	.code {
		font-family: ui-monospace, 'DejaVu Sans Mono', monospace;
	}
	.shown {
		font-size: 22px;
		font-weight: 700;
		text-align: center;
		padding: 10px;
		border: 2px solid var(--ink);
	}
</style>
