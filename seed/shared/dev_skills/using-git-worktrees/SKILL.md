---
name: using-git-worktrees
description: Isolate feature/parallel work in clean git worktrees with verified .gitignore safety and baseline test checks before editing.
metadata:
  model: inherit
  source: obra/superpowers (MIT)
---

# Using Git Worktrees

Use isolated worktrees for parallel tasks or risky refactors without polluting the main checkout.

## Workflow
1. **Verify `.gitignore`:** Ensure worktree/cache paths (`.worktrees/`, `.state/`, `/tmp`) are ignored before creating anything.
2. **Create worktree:** `git worktree add ../wt-<slug> -b feat/<slug>` from a clean base branch.
3. **Baseline check:** Run `PYTHONDONTWRITEBYTECODE=1` tests in the new worktree before making edits so pre-existing failures are known.
4. **Clean up:** After merge, remove the worktree (`git worktree remove ../wt-<slug>`) and prune (`git worktree prune`).
