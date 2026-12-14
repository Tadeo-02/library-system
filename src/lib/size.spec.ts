import { expect, it } from 'vitest';
import { formatSize } from './size.ts';

it.each([
	[0, '1 KB'],
	[872_448, '872 KB'],
	[1_449_000, '1.4 MB']
])('%d -> %s', (bytes, text) => {
	expect(formatSize(bytes)).toBe(text);
});
