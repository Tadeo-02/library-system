# 0002 Money is integer cents

Status: accepted.

**Context.** Floats lose cents in sums and percentages. Totals must always add up.

**Decision.** Every amount is an integer of cents. Percentages are basis points. Rounding is explicit, with
integer division.

**Consequences.** The UI converts only to show or read text (`src/lib/money.ts`).
