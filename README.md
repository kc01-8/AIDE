<p align="center">
  <img src="aide/icon.svg" width="220" alt="AIDE logo">
</p>

<h1 align="center">AIDE</h1>

<p align="center">A new IDE for the Age of AI, rebuilt from first principles.</p>

<p align="center">
  <img src="assets/demo.gif" alt="Four agents at work in AIDE, agents being removed and added, live graphs, styles and the timeline">
</p>

AIDE runs up to four Claude Code agents side by side on one project. Linux only.

- **One prompt for all of them.** Say who should do what, or let the first agent plan the work and hand it out.
- **A live timeline** of commits, tests and docs, for every agent and everyone else on the project.
- **Your branch stays yours.** With Git, each agent works in its own worktree, and you accept, send back or discard the result.
- **Any folder works,** with or without Git.
- **Agents keep running** when the window closes.
- **Live graphs, 28 styles, backgrounds and transparency.** Styles, graphs and keys are small files you can edit.
- **No graphics card needed.** Everything is drawn on the CPU.

## Build

Needs [Rust](https://rustup.rs), Git, the development files of libxkbcommon (`libxkbcommon-dev` on Debian and Ubuntu) and [Claude Code](https://code.claude.com).

```bash
cargo install shpool --version 0.11.8 --locked
git clone https://github.com/kc01-8/AIDE.git
cd AIDE/aide && cargo build --release
target/release/aide PROJECT
```

## Docs

- [User manual](DOCS/USER_MANUAL.md)
- [Change log](DOCS/CHANGELOG.md)
- [Architecture](DOCS/ARCHITECTURE.md), for working on the code

## License

[GPL 3 or later](LICENSE), with an attribution term in [NOTICE](NOTICE).
