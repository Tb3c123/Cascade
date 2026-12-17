---
name: improve-codebase-architecture
description: Audit module boundaries to find shallow wrappers, tighten deep modules, and align package structure with Promote-to-Package rules.
metadata:
  model: inherit
  source: mattpocock/skills (MIT)
---

# Improve Codebase Architecture

Deepen shallow modules and eliminate artificial boundaries without over-engineering.

## Checklist
1. **Spot shallow wrappers:** Flag single-use pass-through helpers, over-fragmented sibling files (`*_part2`, `*_extra`), and leaky internals.
2. **Design deep modules:** Hide complex logic behind a small, stable Facade (`__init__.py` / `index.ts`) with clear Ports & Adapters.
3. **Test at boundaries:** Prefer testing through public module boundaries with fakes/in-memory adapters rather than mocking internal private functions.
4. **Respect file caps:** Keep every module `<= 150` lines and `<= 10` code files per directory.
