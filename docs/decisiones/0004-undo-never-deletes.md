# 0004 Undo never deletes

Status: accepted.

**Context.** Mistakes happen at the counter, and history must stay true.

**Decision.** Undo adds the opposite change, with `undoes` pointing at the first. Sales are voided, not deleted.

**Consequences.** History shows both the mistake and the fix. Each change is undone once.
