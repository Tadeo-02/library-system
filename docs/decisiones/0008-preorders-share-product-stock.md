# 0008 Preorders use the product's own stock

Status: Replaced by 0010 (2026-12-16). Preorders are sold on the shop's website, not in the app.

**Context.** Customers can prepay a preorder in full (no deposit). The shop loads the preorder ahead, with a
quantity.

**Options.** (a) The product's normal stock. (b) A separate preorder stock that turns into normal stock on arrival.

**Decision.** (a). The shop loads the expected copies as a `purchase`, sells them as normal sales, and turns off
`is_preorder` when they arrive. Fewer or more copies are fixed with a loss or an adjustment.

**Why.** No new table, no new stock rules, and sales, voiding and undo work as they are. (b) would need a second
stock, a conversion step and more chances to get the count wrong.

**Consequences.** While `is_preorder` is on, the stock counts copies that are not in the shop yet. Who prepaid
and who already took their copy is not tracked, and doesn't need to be (owner, 2026-12-16).
