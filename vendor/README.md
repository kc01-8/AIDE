# Changed copies of other people's code

## iced_tiny_skia

The CPU renderer from System76's Iced, `tiny_skia/` in https://github.com/pop-os/iced at revision
`b9cb124c830a7c4a62a0c78f2ef2e85a23491904`. MIT licence (`iced_tiny_skia/LICENSE`).

- **Placing:** an image shown at its own size is copied straight to the screen. Before, every pixel went through the
  general drawing path, about 60 times slower than a copy.
- **Loading:** raw pixels are converted directly instead of through an image buffer.

The changes are marked `AIDE` in `src/raster.rs`; `src/engine.rs` passes one extra argument, and `Cargo.toml` names
its dependencies in full. To update Iced, copy the new `tiny_skia/` here, apply these again, and change the revision
in all three `Cargo.toml` files. The build warning about an unused `quality` is theirs.
