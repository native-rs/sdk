# Ordinary Windows frame

`native-window-chrome` owns the native DWM corner preference and the opt-in frame for ordinary windows. It has no dependency on GPUI, IPC, or an installed Path. The tiny crate's declared Rust floor is 1.87, independent of the SDK workspace tools, so existing component builds can adopt it without an artificial MSRV bump. Stable [Path 0.3.72's DWM frame](https://github.com/native-rs/path/blob/06adeaf67eafd74067c10e2618a6c7a31d00fd47/crates/rf-win/src/window.rs#L155-L165) is the implementation reference; the [Design window role](https://github.com/native-rs/design/blob/main/tokens/CONTROLS.md) is nominally 8 DIPs. A test compares that role with SDK's vendored design token in both libraries. Do not copy the main-window radius onto focus indicators, flyouts, menus, or actual capture overlays.

## Adopt

In an ordinary app/settings/setup window on Windows only:

```toml
[target.'cfg(windows)'.dependencies]
# Replace rev with the exact reviewed SDK revision your app packs.
native-window-chrome = { git = "https://github.com/native-rs/sdk", rev = "<sdk revision>" }
```

```rust,ignore
// Own a live, ordinary top-level HWND; this callback runs on its UI thread.
let requested = unsafe { native_window_chrome::apply_path_window_chrome(hwnd) };
```

Call once at HWND creation and recompute on `WM_SETTINGCHANGE`, `WM_THEMECHANGED` and `WM_SYSCOLORCHANGE` (or equivalent framework notifications that occur on the HWND owner's thread). Use the live HWND: do not cast an internal GPUI overlay handle, borrows across HWND destruction, a window owned by Explorer, or one belonging to a foreign process/thread. The helper also rejects layered, no-activate and tool windows. It is not a custom region or a setting that must be turned on globally. Keep keyboard focus, caption/nonclient hit testing, Aero shadow, existing dark-titlebar/Mica policy, and style ownership in the application or framework.

In the standard theme, the helper requests `ROUND` and no accent outline. If Windows rejects the round request, the helper does not hide the border. In High Contrast or when settings cannot be read, it requests the system default corner and border, independently, preserving the accessible system frame. A return value is the HRESULT of the DWM requests, not a result of analyzing rendered pixels.

## Bridge boundary

Bridge continues to own theme/backdrop resolution, and IPC/host behavior is unrelated. Its existing `WindowChrome` fields and default Mica behavior are unchanged. The generic `request_corner_preference` is the one low-level operation Bridge can delegate to for its current corner-only call. It does not impose the Path frame's border policy. When explicitly opting into the Path frame on a single HWND, do not call Bridge and the helper from competing callbacks: run any Bridge backdrop/titlebar work first, and let the explicitly applied Path frame own the corner/border preference last. Existing Path code is not part of this migration, and does not have to adopt the new helper.

## Acceptance

Run `cargo test --locked -p native-window-chrome -p native-ui -p native-setup`. On ordinary Windows 11 with DWM, run the setup fixture and use `scripts/check-setup.ps1 -VerifyRenderedCorners` to check all four corners on an actual backing surface. Also verify the taskbar icon, titlebar hit testing, keyboard focus, high contrast and DPI 100%/150%. Hosted Windows may accept DWM attributes without painting all corners; a VM screenshot is not physical Windows 11 acceptance. Microsoft documents [when the compositor suppresses rounding](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/ui/apply-rounded-corners). See [#24](https://github.com/native-rs/sdk/pull/24) for the independently observed DWM SET policies and evidence limits before extraction to this helper.
