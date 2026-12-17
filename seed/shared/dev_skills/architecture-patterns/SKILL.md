---
name: architecture-patterns
description: Apply Clean Architecture, Hexagonal Architecture, and Domain-Driven Design to keep systems modular, testable, decoupled, and maintainable.
metadata:
  model: inherit
  source: rmyndharis/antigravity-skills (MIT)
---

# Architecture Patterns (Clean, Hexagonal & DDD)

## Use This Skill When
- Designing system boundaries, module structure, and data flow for a new service or app.
- Decoupling business logic from frameworks, databases, CLIs, or external APIs.
- Splitting monolithic files/modules into focused units (`<= 150 lines/file`).

## Core Dependency Rules
1. **Dependency Inversion:** High-level domain/business logic never imports low-level infrastructure (DB, HTTP, filesystem, subprocess). Depend on interfaces/ports instead.
2. **Clean Architecture Layers:**
   - `Domain / Entities`: Pure data structures and invariants (zero framework imports).
   - `Use Cases / Services`: Application orchestration depending only on ports.
   - `Adapters / Infrastructure`: Concrete DB, HTTP, CLI, or filesystem implementations.
3. **Hexagonal (Ports & Adapters):** External inputs (CLI, HTTP, UI) enter via Driving Ports; external side effects (DB, API, Docker) exit via Driven Adapters — making unit tests fast with in-memory fakes.
4. **Domain-Driven Boundaries:** Group code by cohesive feature/bounded context rather than giant catch-all `utils.py` files; keep explicit DTOs at boundaries.

## Promote-to-Package & Design-Pattern Split (Anti-Flat-Split)
- **Never split horizontally** into sibling files like `*_part2`, `*_extra`, `*_misc`, `*_helpers2`, `*_utils2`, or leave `> 10` code files flat in one folder.
- When a module needs `>= 2` files, **promote it into a `<feature>/` package folder** with a single **Facade / Barrel** entrypoint (`__init__.py` or `index.ts`):
  - Multi-branch `if/elif/switch` → **Strategy + Registry** (`strategies/` + `registry.py`).
  - Mixed business logic + DB/API/IO → **Ports & Adapters / Repository** (`service.py` + `repository.py` + `models.py`).
  - Large UI component → **Compound Components + Custom Hook** (`<Name>/index.tsx` + `use<Name>.ts`).
- Include a compact **Folder Tree (`<= 6` lines)** in the Action Plan before creating new modules.

## Verification Checklist
- Can core business logic be unit-tested in milliseconds without network, Docker, or real DB?
- Does each module have one clear responsibility, stay `<= 150` lines, and live inside a cohesive feature package (`<= 10` code files/dir)?
- Are side effects isolated at the edges with explicit error handling?
