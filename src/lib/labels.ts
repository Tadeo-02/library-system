import type { Kind, Payment, PriceBatchMode, Sale } from './api.ts';
import { formatCents } from './money.ts';

// The database keeps short English codes. These are their names on screen.

export const kindLabels: Record<Kind, string> = { book: 'Libro', comic: 'Cómic', other: 'Merch' };

export const paymentLabels: Record<Payment, string> = {
	cash: 'Efectivo',
	card: 'Tarjeta',
	transfer: 'Transferencia',
	other: 'Otro',
	web: 'Web (ya pagado)'
};

/** How a sale was paid: "Efectivo", or "Efectivo $ 5.000 + Tarjeta $ 7.000". */
export function paymentText(
	s: Pick<Sale, 'payment_method' | 'second_payment' | 'total_cents'>
): string {
	const first = paymentLabels[s.payment_method];
	if (!s.second_payment) return first;
	const { method, cents } = s.second_payment;
	return `${first} ${formatCents(s.total_cents - cents)} + ${paymentLabels[method]} ${formatCents(cents)}`;
}

const reasonLabels: Record<string, string> = {
	initial: 'Stock inicial',
	purchase: 'Compra',
	sale: 'Venta',
	return: 'Devolución',
	adjustment: 'Ajuste',
	loss: 'Pérdida',
	auto_adjustment: 'Ajuste automático'
};

export function reasonLabel(reason: string): string {
	return reasonLabels[reason] ?? reason;
}

/** "+10 %", "-$ 500", "Fijado en $ 9.000", "Lista de precios". */
export function priceChangeLabel(mode: PriceBatchMode, value: number): string {
	if (mode === 'import') return 'Lista de precios';
	if (mode === 'set') return `Fijado en ${formatCents(value)}`;
	const sign = value > 0 ? '+' : '';
	if (mode === 'amount') return sign + formatCents(value);
	return `${sign}${(value / 100).toLocaleString('es-AR')} %`;
}

/** "1 producto", "1.001 productos". */
export function count(n: number, one: string, many: string): string {
	return `${n.toLocaleString('es-AR')} ${n === 1 ? one : many}`;
}
