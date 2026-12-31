<p align="center">
  <img src="aide/icon.svg" width="220" alt="AIDE logo">
</p>

<h1 align="center">AIDE</h1>

<p align="center">A new IDE for the Age of AI, rebuilt from first principles.</p>

<p align="center">
  <img src="assets/demo.gif" alt="Four agents at work in AIDE, agents being removed and added, live graphs, styles and the timeline">
</p>

<div align="center">

One Claude Code is easy. With four, you spend the day hunting for the terminal that's waiting on you, and working out which
one broke the build.

AIDE puts all four on one screen, so you can see who's working, who's finished and who needs an answer. Tell any of them what
to do from a single prompt, or describe the whole job and let the first agent split it up for the rest.

They can all work on the same code at once. In a Git project each agent gets its own copy, so they can't overwrite each other,
and nothing touches your branch until you accept it. If you don't like what one did, throw it out and send it back in.

You don't have to sit and watch, either. Close the window and they keep going. When you come back, the timeline shows what
each one did, which tests passed and what's coming next.

It runs on Linux and doesn't need a graphics card. And it can look like a quiet gray editor or like Nyan Cat, whichever gets
you through the day.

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
