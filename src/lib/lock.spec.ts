import { expect, it } from 'vitest';
import { newPasswordError } from './lock.ts';

it('asks for at least 6 characters', () => {
	expect(newPasswordError('12345', '12345')).toMatch(/al menos 6/);
	// Characters, not bytes.
	expect(newPasswordError('ñandú!', 'ñandú!')).toBe('');
});

it('asks for the same password twice', () => {
	expect(newPasswordError('secreto1', 'secreto2')).toMatch(/no son iguales/);
	expect(newPasswordError('secreto1', 'secreto1')).toBe('');
});
