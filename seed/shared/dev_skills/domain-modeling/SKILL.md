---
name: domain-modeling
description: Model domain entities, invariants, and invalid-state-unrepresentable types/schemas before implementing business logic.
metadata:
  model: inherit
  source: mattpocock/skills (MIT)
---

# Domain Modeling

Make illegal states unrepresentable at trust boundaries before writing service logic.

## Principles
1. **Parse, don't validate:** Convert raw untrusted input (HTTP/JSON/CLI/env) into strict typed models (Pydantic/dataclasses/Zod/discriminated unions) once at the boundary.
2. **Explicit state machines:** Model lifecycles (`PENDING | RUNNING | DONE | BLOCKED`) as explicit enums/literals rather than loose boolean flags.
3. **Co-locate invariants:** Keep validation rules and state transitions close to the domain type, not scattered across callers.
4. **Keep it minimal:** Model only the states and fields needed right now (YAGNI).
