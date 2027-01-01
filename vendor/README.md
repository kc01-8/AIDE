# Changed copies of other people's code

## iced_tiny_skia

The CPU renderer from System76's Iced, `tiny_skia/` in https://github.com/pop-os/iced at revision
`b9cb124c830a7c4a62a0c78f2ef2e85a23491904`. MIT licence (`iced_tiny_skia/LICENSE`).

- **Placing:** an image shown at its own size is copied straight to the screen. Before, every pixel went through the
  general drawing path, about 60 times slower than a copy.
- **Boxes and letters:** drawn straight onto the pixels (`src/direct.rs`). Before, everything partly outside its area
  went through a mask as large as the window. Only shapes and pictures that are turned or see-through still do.
- **Repainting:** areas are rounded out to whole pixels, and become one when they cover much of the space around them.
- **Text:** lines start on whole pixels, and the font tool is kept between frames.
- **See-through:** `set_clear(shapes, text)` makes all boxes and all letters fainter.
- **Fisheye effect and scanlines:** `lens.rs` changes the finished picture, called from `window/compositor.rs`.
- **Loading:** raw pixels are converted directly instead of through an image buffer.

The changes are marked `AIDE` in `src/raster.rs`, `engine.rs`, `lib.rs`, `text.rs` and `window/compositor.rs`.
`src/direct.rs` and `src/lens.rs` are ours, and `Cargo.toml` names its dependencies in full. To update Iced, copy the new `tiny_skia/` here, apply these again, and change the revision
in every `Cargo.toml` that names it (`grep -l pop-os/iced */Cargo.toml vendor/*/Cargo.toml`). The build warning about an unused `quality` is theirs.

## softbuffer

Puts the drawn pixels into the window. System76's copy, https://github.com/pop-os/softbuffer at tag `cosmic-4.0`
(`c2b2c19ddb38ff17495643699f97cb1f2064a1be`), the one their Iced uses. MIT or Apache 2.0 licence, both in the folder.

- **See-through windows on X11:** `supported_visuals` in `src/x11.rs` also takes a depth of 32, as newer versions of the original do.
- `Cargo.toml` leaves out the tests, examples and what only they need.
