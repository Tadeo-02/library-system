import type { Payment, SecondPayment } from './api.ts';
import { parseCents } from './money.ts';

// Two payment methods in one sale (sales rule 10). The clerk types what goes by card or transfer, and the
// app works out the rest.

const digital = (m: Payment) => m === 'card' || m === 'transfer';

export interface Split {
	/** The method whose amount the clerk types: the digital one. With two, the second. With none, `other`. */
	typedMethod: Payment;
	restMethod: Payment;
	/** What is left for `restMethod`. Null until a valid amount is typed. */
	rest: number | null;
	/** What the sale sends. Null until a valid amount is typed. */
	second: SecondPayment | null;
}

export function splitPayment(first: Payment, second: Payment, typed: string, total: number): Split {
	const firstTyped = digital(first) ? !digital(second) : second === 'cash';
	const typedMethod = firstTyped ? first : second;
	const restMethod = typedMethod === first ? second : first;
	const cents = parseCents(typed);
	if (cents === null || cents <= 0 || cents >= total)
		return { typedMethod, restMethod, rest: null, second: null };
	const rest = total - cents;
	return {
		typedMethod,
		restMethod,
		rest,
		second: { method: second, cents: typedMethod === second ? cents : rest }
	};
}

/** The second method offered first: what is most often mixed with `first`. */
export function otherMethod(first: Payment): Payment {
	return first === 'cash' ? 'card' : 'cash';
}
