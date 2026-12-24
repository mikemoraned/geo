# Launch Claude Code under the safehouse sandbox, with read-only access to the shared ESP-IDF install and read/write access to Deno's cache.
claude:
    safehouse --add-dirs-ro "$HOME/.espressif" --add-dirs "$HOME/Library/Caches/deno" claude --permission-mode auto

bobby_worktree := home_directory() / "Code/mine/bobby_worktrees/claude-dev-migrate"

# Launch Claude Code as `claude` does, adding read/write access to the bobby worktree and to Claude Code's per-project memory under ~/.claude/projects.
claude-dev-migrate:
    safehouse --add-dirs-ro "$HOME/.espressif" --add-dirs "$HOME/Library/Caches/deno:$HOME/.claude/projects:{{bobby_worktree}}:$(git -C {{bobby_worktree}} rev-parse --path-format=absolute --git-common-dir)" claude --permission-mode auto

# Install the repo-wide tools an app relies on, once per machine.
prerequisites:
    cargo install --git https://github.com/mikemoraned/prose-gate
    cargo install --git https://github.com/mikemoraned/doclinks
