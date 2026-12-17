---
name: code-simplifier
description: Simplify and refine recently modified code for clarity, low complexity, and zero dead code while preserving 100% existing behavior.
metadata:
  model: inherit
  source: getsentry/skills (MIT) + Martin Fowler Refactoring
---

# Code Simplifier (Post-Diff Polish & Dead-Code Cleanup)

## Use This Skill When
- Immediately after a feature or bugfix passes tests, before final commit / handoff.
- When `dev-refactor` reviews a PR/diff for readability, nesting depth, or leftover dead code.

## Core Simplification Rules (Behavior-Preserving Only)
1. **Scope Strictly to the Diff:** Inspect `git diff` and simplify only touched modules; never rewrite unrelated working code.
2. **Flatten Control Flow:** Replace deep nested `if/else` blocks with early returns / guard clauses; keep cyclomatic complexity low (`C901 <= 10`).
3. **Remove Speculative Abstractions:** Delete unused wrappers, single-use indirections, redundant comments restating code, and dead branches/exports.
4. **Clarify Names & Boundaries:** Prefer explicit intention-revealing names over terse abbreviations; keep functions focused and files `<= 150 lines` inside cohesive feature packages.
5. **Pair with 0-Token Static Scans (before reporting DONE):**
   - **Python:** `ruff check --cache-dir /tmp/.ruff_cache .` (+ `vulture` for dead code when installed).
   - **TS / JS:** `npx knip` (unused files/exports/deps) + `biome check` (or project linter).

## Delivery Checklist
- Zero behavioral changes: full unit/integration test suite re-run via `/tmp` and 100% PASS.
- Zero unused imports, dead helpers, orphan exports, or over-nested conditionals in the diff.
- Diff is smaller, clearer, and passes both 0-token static checks.
