# Launch Claude Code under the safehouse sandbox, with read-only access to the shared ESP-IDF install and read/write access to Deno's cache.
claude:
    safehouse --add-dirs-ro "$HOME/.espressif" --add-dirs "$HOME/Library/Caches/deno" claude --permission-mode auto

prose_gate_checkout := home_directory() / "Code/mine/prose-gate"
claude_dev_checkout := home_directory() / "Code/mine/claude-dev"
doclinks_checkout := home_directory() / "Code/mine/doclinks"
bobby_worktree := home_directory() / "Code/mine/bobby_worktrees/claude-dev-migrate"
fosdem_worktree := home_directory() / "Code/mine/fosdem_worktrees/fosdem-2027-pre"

# Launch Claude Code as `claude` does, adding read/write access to prose-gate, claude-dev, doclinks, and the bobby and fosdem worktrees, which must already exist.
claude-dev-migrate:
    safehouse --add-dirs-ro "$HOME/.espressif" --add-dirs "$HOME/Library/Caches/deno:{{prose_gate_checkout}}:{{claude_dev_checkout}}:{{doclinks_checkout}}:{{bobby_worktree}}:$(git -C {{bobby_worktree}} rev-parse --path-format=absolute --git-common-dir):{{fosdem_worktree}}:$(git -C {{fosdem_worktree}} rev-parse --path-format=absolute --git-common-dir)" claude --permission-mode auto

# Install the repo-wide tools an app relies on, once per machine.
prerequisites:
    cargo install --git https://github.com/mikemoraned/prose-gate
    cargo install --git https://github.com/mikemoraned/doclinks
