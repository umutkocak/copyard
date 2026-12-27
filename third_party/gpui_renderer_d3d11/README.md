# GPUI's Direct3D renderer, with two changes

This is `gpui_renderer_d3d11` 0.3.0 from crates.io (Apache-2.0, see `LICENSE-APACHE`),
written by the GPUI authors at <https://github.com/zed-industries/gpui>.

The first is one argument in `src/directx_renderer.rs`, in `DirectComposition::new`:

```diff
-let comp_target = unsafe { comp_device.CreateTargetForHwnd(hwnd, false) }?;
+let comp_target = unsafe { comp_device.CreateTargetForHwnd(hwnd, true) }?;
```

A window has two places for composition content: one below its children and one above them.
GPUI uses the lower one. Copyard needs that place for the blurred glass panes behind the
panel (`crates/copyard-platform/src/window/glass.rs`), so GPUI draws in the upper one
instead.

The second is about memory, because a window of Copyard is hidden almost all of the time. In the same
file, `rest` makes the picture of a window tiny and lets the driver give back what it keeps for the
next frames. Whoever draws next wakes the renderer with `wake`. Nothing else is different.

The copy is used through `[patch.crates-io]` in the workspace's `Cargo.toml`. To update it,
copy the new release over this folder, make the same changes, and update the version there.
