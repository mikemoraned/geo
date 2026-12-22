# Launch Claude Code under the safehouse sandbox, with read-only access to the shared ESP-IDF install and read/write access to Deno's cache.
claude:
    safehouse --add-dirs-ro "$HOME/.espressif" --add-dirs "$HOME/Library/Caches/deno" claude --permission-mode auto

# Build the repo-wide tools an app relies on; a fresh checkout needs it once.
prerequisites:
    cd tools/prose-gate && just build
