---
name: verification-before-completion
description: Iron law: run fresh verification commands and read full output before claiming any task is DONE, fixed, or passing.
metadata:
  model: inherit
  source: obra/superpowers (MIT)
---

# Verification Before Completion

Evidence before assertions, always.

## Iron Law
**NO completion claims without fresh verification output in the current turn.**

## Gate Checklist
1. **Identify the proof:** Which command proves the claim (`unittest`, `pytest`, `ruff`, `curl`, `docker inspect`)?
2. **Run it fresh:** Execute the full command now — never rely on memory, "should pass", or an earlier run before the last edit.
3. **Read the output:** Confirm exit code `0` and zero hidden failures or skipped assertions.
4. **Report honestly:** State exact pass counts and any remaining unchecked scope (`Chưa kiểm tra / Rủi ro còn lại`).
