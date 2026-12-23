import type { PriceListFile } from './api.ts';

/** The list opened from Precios, waiting for the import screen to take it. */
let waiting: PriceListFile | null = null;

export function handOver(file: PriceListFile) {
	waiting = file;
}

/** The waiting list, once: coming back to the screen later starts empty. */
export function takeOver(): PriceListFile | null {
	const file = waiting;
	waiting = null;
	return file;
}
