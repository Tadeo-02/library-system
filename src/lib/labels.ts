import type { Kind, Payment } from './api.ts';

// The database keeps short English codes. These are their names on screen.

export const kindLabels: Record<Kind, string> = { book: 'Libro', comic: 'Cómic', other: 'Otro' };

export const paymentLabels: Record<Payment, string> = {
	cash: 'Efectivo',
	card: 'Tarjeta',
	transfer: 'Transferencia',
	other: 'Otro'
};

const reasonLabels: Record<string, string> = {
	initial: 'Stock inicial',
	purchase: 'Compra',
	sale: 'Venta',
	return: 'Devolución',
	adjustment: 'Ajuste',
	loss: 'Pérdida'
};

export function reasonLabel(reason: string): string {
	return reasonLabels[reason] ?? reason;
}

/** "1 producto", "1.001 productos". */
export function count(n: number, one: string, many: string): string {
	return `${n.toLocaleString('es-AR')} ${n === 1 ? one : many}`;
}
