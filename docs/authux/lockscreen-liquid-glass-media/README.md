# Mac lock screen: Liquid Glass media player, expanded cover & PIN focus fixes

A patch for the AuthUX source used by the Mac lock screen (`AuthUX-source-35f6109.tar.gz`, attached to the `build-71` release).
It is derived from AuthUX and stays under **GPL-3.0** (`LICENSE-GPL-3.0.txt`), not the WacOS license.

Apply it at the root of the extracted source, then build `Release.GE` x64:

```
git apply authux-lockscreen-liquid-glass-media.patch
```

## Fixes

- **Immediate PIN typing after lock:** gives focus to the credential edit box immediately instead of waiting for user interaction, and removes the bottom hint/bar artifact and stray scrollbars inside the edit area.
- **Numpad input with NumLock off:** forwards numpad `VK_NUMPAD0`–`VK_NUMPAD9` / navigation keys cleanly as digits even when NumLock is disabled.
- **Unsupported top-right glyph boxes:** avoids tofu glyph boxes when SF Symbols aren't loaded.
- **Expanded cover GPU stability (`amdxx64`):** hardens expanded cover mode rendering and video/shader resource lifecycles so toggling expanded cover or locking with video canvas does not crash and fall back to the default lock screen.

## New

- **Inter typography for Date & Clock:** tunes display layout and optical sizing for high-DPI lock screens while maintaining sharp text rendering.
- **Liquid Glass media card:** persistent lockscreen player backed by WacOS shared memory (`Local\WacOSAuthMediaState` / `Local\WacOSAuthMediaCmd`), displaying real-time audio visualizer bars, high-resolution artwork, seekable progress, mute/volume/device switching, and transport controls.
- **Expanded Album Cover mode:** clicking the album art smoothly expands into a dimmed ambient full-screen cover view with subtle pause shrink, typing-triggered PIN reveal from the bottom edge, and a **toggleable Apple Music animated canvas** button with a circular download-progress ring (crossed out when unavailable).
- **Unlock transition:** smooth unlock animation once Windows accepts the credential.
