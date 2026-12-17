---
name: writing-for-agents
description: Write ultra-concise, deterministic AGENTS.md, SKILL.md, and prompt contracts optimized for low token overhead and reliable compliance.
metadata:
  model: inherit
  source: mattpocock/skills (MIT)
---

# Writing for Agents

Every token in `AGENTS.md` and `SKILL.md` competes for attention on every turn — make every line earn its place.

## Rules
1. **Imperative & verifiable:** Write concrete commands and pass/fail checks (`Run X`, `Max 150 lines`), never vague prose ("try to write clean code").
2. **Progressive disclosure:** Keep always-loaded files (`AGENTS.md`, `CATALOG.md`) tiny; move deep procedures into Lazy-Load `SKILL.md` files.
3. **Zero duplication:** Point to a single source of truth instead of repeating rules across multiple files.
4. **Test with real runs:** If an agent misbehaves, tighten the exact trigger/constraint rather than adding paragraphs.
