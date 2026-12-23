# Open questions

Don't decide these alone. Ask the owner, then move the answer into the right page.

## Still in docs/preguntas-local.md

Questions 4–17 (Windows version, invoicing, merch). That file stays until they are answered.

## New

- **How the shop gives discounts: to confirm.** Each box has a `%` / `$` switch that starts in `%`, on an assumption
  (sales rule 30; owner, 2026-12-23). To ask:
  1. Do they think of a discount as a percentage, an amount in pesos or the final price?
  2. Always the same percentages (5, 10, 15) or any?
  3. More often on one product or on the whole sale?
  4. When do they give a discount on a book or comic?
  5. How do they enter it in today's system, and what bothers them about it?

- **Payment method "Otro": to confirm with the shop.** It was removed on an assumption (sales rule 28; owner,
  2026-12-23). To ask: do they take anything besides cash, card and transfer (Mercado Pago with QR, a gift voucher,
  a credit note)? If so, a button with that name is added.

- **A sale discount of exactly 10 % refused by one cent.** With books whose line totals aren't a multiple of 10 cents
  (two at $19,99), the cent left over (sales rule 23) can push one past the 10 % cap ([prices.md](prices.md) rule 9),
  and the sale is refused. Typing the amount in `$`, a few cents lower, works. To ask the owner: may the cent left
  over go to a line that still has room, or be dropped? (Reviewer, 2026-12-23.)

- **Exchanges: to confirm with the shop.** The customer pays the difference or gets it back, on an assumption (sales
  rules 31 to 34; owner, 2026-12-23). To ask: when the new product costs less, do they give the money back?

- **Something returned damaged: to confirm with the shop.** The app gives the money back and counts it as a loss, on an
  assumption (sales rule 29; owner, 2026-12-23). To ask: do they give the money back, or only swap it for another one?

- **Discontinued** (was catalog rule 15): a mark apart from `active` for a product that can't be ordered again
  but still sells while it has stock. On hold (owner, 2026-12-18): the app has no restock list, so the mark would
  have no effect. Take it up again if a restock list is built (e.g. from `min_stock`): a discontinued product
  would stay off that list. Open then: does it block a `purchase`, can it be unmarked, is it hidden at stock 0.

- **Who hosts the online database, and what it costs per month.** Not talked about with the client yet. Needed
  before online mode is turned on (decision 0009).
- **Invoicing preorders** (decision 0010): the owner thinks the invoice is made when the customer pays on the
  website, which can be weeks before pickup. To confirm with the accountant. If so, the app never invoices a
  `web` sale. If the accountant says it is made at pickup, the app invoices it then, and the 5-day limit below
  doesn't bite.
- **Invoicing, for the accountant** (HU-04). The owner's idea: sales made offline get their invoice when the
  connection returns, and fair sales maybe aren't invoiced. What was found on 2026-12-16, to check with the
  accountant, not legal advice:
  - Every sale to a final consumer must have an electronic invoice, whatever the amount, for monotributo too
    (ARCA, Monotributo > Comprobantes). Not invoicing fair sales needs the accountant's OK.
  - An invoice for goods can carry a date up to 5 calendar days before or after it is requested, within the same
    month (ARCA's WSFEv1 manual for RG 4291). A blog says RG 5866/2026 changed this from 2026-07-01; not checked
    against the official text.
  - Since 2026-08-01 the CAEA (invoicing without a connection, informed later) is only for contingencies, such
    as a connection failure (RG 5782 and 5852/2026, per blogs; not checked against the official text).
