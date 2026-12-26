# Launch Claude Code under the safehouse sandbox, with read-only access to the shared ESP-IDF install and marimo's state, and read/write access to Deno's cache.
claude:
    safehouse --add-dirs-ro "$HOME/.espressif:$HOME/.local/state/marimo" --add-dirs "$HOME/Library/Caches/deno" claude --permission-mode auto

# Install the repo-wide tools an app relies on, once per machine.
prerequisites:
    cargo install --git https://github.com/mikemoraned/prose-gate
    cargo install --git https://github.com/mikemoraned/doclinks
