# 0010 Preorders are sold on the website; the app records the pickup

Status: accepted (owner, 2026-12-16), except the `web` payment method (sales rule 25, proposed) and invoicing
(to confirm with the accountant). Not built. Replaces 0008.

**Context.** Preorders are sold and prepaid on the shop's website, which has its own system and doesn't sync
with the app. At the counter the shop only makes the invoice. (Owner, 2026-12-16.) Decision 0008 assumed the
preorder was sold and paid in the app.

**Decision.**

- The app doesn't record the preorder or its payment: that stays in the website's system.
- When the copies arrive, the shop loads them as a `purchase`, like any other stock, and turns off
  `is_preorder`.
- When the customer picks up the copy, the clerk makes a sale in the app. Stock goes down. Proposed: it uses a
  new payment method, `web` ("Web (ya pagado)"), so the money is not counted as money in the drawer.
- Each line takes the price the product had on the day the customer paid on the website: the clerk enters that
  day, as with fair sales (sales rule 20). (Owner, 2026-12-16.)

**Why.** The sale is always made with the copy in hand, so it doesn't clash with offline sales (0009), and stock
never counts copies that aren't in the shop yet.

**Consequences.**

- The copies waiting for their customers are in the app's stock. The app doesn't hold them apart, so a clerk
  could sell one at the counter. The shop has to keep them apart on the shelf, or ask for a way to hold them in
  the app.
- The owner thinks the invoice is made when the customer pays on the website, not at pickup. If so, the app must
  never invoice a `web` sale again (HU-04). To confirm with the accountant.
- Stock rules 7–9 change: see [stock.md](../negocio/stock.md). `is_preorder` becomes only a label in the catalog.
