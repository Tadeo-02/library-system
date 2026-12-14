import { expect, it } from 'vitest';
import { daysSince } from './api.ts';

it('counts whole days since a database time', () => {
	const now = Date.parse('2026-12-14T12:00:00Z');
	expect(daysSince('2026-12-14 11:00:00', now)).toBe(0);
	expect(daysSince('2026-12-06 11:00:00', now)).toBe(8);
});
