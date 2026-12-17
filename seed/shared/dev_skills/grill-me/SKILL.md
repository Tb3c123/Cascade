---
name: grill-me
description: Relentlessly interview the user one question at a time to stress-test a plan or design and resolve every hidden edge case before coding.
metadata:
  model: inherit
  source: mattpocock/skills (MIT)
---

# Grill Me — Design & Spec Stress-Test

Interview the PO relentlessly about every branch of a plan or design until shared understanding is 100% locked.

## Rules
1. **Walk the decision tree:** Start from core user goal → data boundaries → failure modes → deployment/ops constraints.
2. **One question at a time:** Ask one sharp question per turn, always offering a **recommended answer** based on codebase evidence.
3. **Explore before asking:** Read relevant files in the repo first so you never ask questions the code already answers.
4. **Stop when aligned:** As soon as all critical decisions are resolved, summarize the locked spec in ≤ 8 bullets and move to planning.
