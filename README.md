<p align="center">
  <img src="aide/icon.svg" width="220" alt="AIDE logo">
</p>

<h1 align="center">AIDE</h1>

<p align="center">A new IDE for the Age of AI, rebuilt from first principles.</p>

<p align="center">
  <img src="assets/demo.gif" alt="Four agents at work in AIDE, agents being removed and added, live graphs, styles and the timeline">
</p>

AIDE is a Linux desktop app that runs up to four Claude Code sessions in one window, all on the same project.

You can type to each agent directly, or use the master prompt at the top to send work to any of them by name. If you ask
it to plan or split up a bigger job, the first agent does the planning and hands parts to the others.

In a Git project, every agent has its own worktree and branch. You read the changes, then merge them, send them back with
a comment, or throw them out. Without Git, the agents all work in the folder itself.

The timeline shows commits, test runs and doc changes as they happen, including commits from other people on the repo.
Closing the window leaves the agents running in the tray.

Styles, graphs and shortcuts can be changed in Settings or in TOML files under `~/.config/aide`. AIDE draws on the CPU, so
it doesn't need a graphics card.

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
