# 0005 ISBNs and barcodes can be shared

Status: accepted.

**Context.** Variant covers and reprints carry the same ISBN or barcode.

**Decision.** No unique rule on `isbn` or `barcode`. Saving a shared code asks twice. A scan with several matches
lets the seller pick.

**Consequences.** A scan is not always one product. `sku` stays unique.
