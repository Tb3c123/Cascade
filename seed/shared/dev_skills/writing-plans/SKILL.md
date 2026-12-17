---
name: writing-plans
description: Write crisp, zero-ambiguity implementation plans (3-6 scoped steps) with exact file paths, verification commands, and pass/fail gates.
metadata:
  model: inherit
  source: obra/superpowers (MIT)
---

# Writing Implementation Plans

Write plans clear enough for an isolated worker (`agy_dispatch`) with zero prior context to execute safely.

## Rules
1. **Scoped steps (3–6 steps):** Each step targets one coherent change (`<= 150` lines/file).
2. **Exact paths & contracts:** Name every file to create/modify, function/type signatures, and boundaries.
3. **Test & check first:** Every step must specify the exact command that proves it passed (e.g. `pytest`, `unittest`, `ruff`).
4. **Stop-on-failure gate:** Workers must stop and report after 2 consecutive tool failures instead of looping.
5. **DRY & YAGNI:** Reuse existing helpers; no speculative abstractions.
