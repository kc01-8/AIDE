# AIDE

Runs up to four Claude Code agents side by side on one project. Linux only.

- With Git, each agent works in its own worktree and branch, and nothing reaches your branch until you accept it.
- Without Git, any folder works: the agents share it.
- Agents keep running when the window closes.
- A live timeline of your commits and what the agents are doing.
- Drawn on the CPU, so it needs no graphics card.

## Build

Needs [Rust](https://rustup.rs), Git, the development files of libxkbcommon (`libxkbcommon-dev` on Debian and Ubuntu) and [Claude Code](https://code.claude.com).

```bash
cargo install shpool --version 0.11.8 --locked
cd aide && cargo build --release
target/release/aide PROJECT
```

## Docs

- [User manual](DOCS/USER_MANUAL.md)
- [Change log](DOCS/CHANGELOG.md)
- [Architecture](DOCS/ARCHITECTURE.md), for working on the code

## License

[GPL 3 or later](LICENSE), with an attribution term in [NOTICE](NOTICE).
