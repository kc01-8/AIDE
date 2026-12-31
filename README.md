<p align="center">
  <img src="aide/icon.svg" width="220" alt="AIDE logo">
</p>

<h1 align="center">AIDE</h1>

<p align="center">A new IDE for the Age of AI, rebuilt from first principles.</p>

<p align="center">
  <img src="assets/demo.gif" alt="Four agents at work in AIDE, agents being removed and added, live graphs, styles and the timeline">
</p>

<div align="center">

Run four Claude Code agents on the same project and see what all of them are doing on one screen.

Give each one a task, or describe the whole job and let the first agent split it up.

Every agent works in its own copy of your repo, so they don't get in each other's way, and you decide what gets merged.

Close the window and they keep working. The timeline shows you what you missed.

For Linux. No graphics card needed.

</div>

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
