# 0003 Stock changes only through movements

Status: accepted.

**Context.** The owner must be able to see why stock is what it is.

**Decision.** Every change is a `stock_movements` row with a reason. A trigger updates `products.stock_qty`.

**Consequences.** Stock is auditable. Nothing may update `stock_qty` directly.
