/** Rule 3 of docs/negocio/access.md. The backend checks it too. */
export const MIN_PASSWORD = 6;

/** A new password, typed twice. Returns what is wrong, or '' when it can be saved. */
export function newPasswordError(password: string, again: string): string {
	if ([...password].length < MIN_PASSWORD)
		return `La contraseña tiene que tener al menos ${MIN_PASSWORD} caracteres.`;
	if (password !== again) return 'Las dos contraseñas no son iguales. Escribila de nuevo.';
	return '';
}
