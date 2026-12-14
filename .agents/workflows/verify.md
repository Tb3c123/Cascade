# Verify Project

1. `PYTHONDONTWRITEBYTECODE=1 python3 /mnt/disk1/Workspace/shared/tools/guardrails/pre_tool_guard.py --audit-repo .`
2. `ruff check --cache-dir /tmp/.ruff_cache .`
3. `PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s tests -p "test_*.py"`
