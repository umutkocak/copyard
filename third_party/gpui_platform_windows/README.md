# GPUI's Windows platform, with a frame thread that can sleep

This is `gpui_platform_windows` 0.3.0 from crates.io (Apache-2.0, see `LICENSE-APACHE`),
written by the GPUI authors at <https://github.com/zed-industries/gpui>.

GPUI has a thread that waits for every refresh of the screen and then asks each window for a
frame, also when no window can be seen. Copyard is hidden almost all of the time, so this
thread was nearly everything it did. The copy adds:

- `src/idle.rs`: a wait that ends when a window becomes visible, or after half a second.
- `src/platform.rs`, `begin_vsync_thread`: while no window is visible, the thread waits there
  instead of waiting for the screen.
- `src/window.rs`, `window_procedure`: a window that was just shown ends that wait. Its first
  frame does not have to wait for the next refresh either.

GPUI solved the same problem in its own way after 0.3.0
(<https://github.com/zed-industries/gpui/pull/711>).

The island is a layered window, so that the pointer goes through where it is empty. A window
that becomes layered while it is hidden is to be painted as far as Windows is concerned, and
`ValidateRect` does nothing for a hidden window. So `WM_PAINT` came without a pause and kept
one processor core busy. The copy also changes:

- `src/events.rs`, `validate_window`: a hidden window is validated with `BeginPaint` and
  `EndPaint`, which work for it too.

When the pointer leaves a window, the other systems say so, and Windows only stopped to report
movements. What lay below the pointer stayed highlighted. So the copy also changes:

- `src/events.rs`, `handle_mouse_leave_msg`: tells the window that the pointer is gone. Windows also
  sends this message when the pointer goes from the content to the title bar or back, a moment after
  the first movement there. That one is left out, or the window forgets that the pointer is on a
  button and the next click does nothing.

The edge that resizes a window lay over the upper quarter of the buttons in the title bar:

- `src/events.rs`, `handle_hit_test_msg`: the buttons come first.

`crates/copyard-platform/src/windows/memory.rs` gives memory back while nobody needs the panel. The windows
take part in that:

- `src/events.rs`, `handle_compacting`: a hidden window that gets `WM_COMPACTING` lets its renderer rest,
  and `draw_window` wakes it. See the README of `gpui_renderer_d3d11`.

This folder goes away with the first release of GPUI that has all of this.

The copy is used through `[patch.crates-io]` in the workspace's `Cargo.toml`.
