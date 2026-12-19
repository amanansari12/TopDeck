# TopDeck v1.2.2 — Release Notes

A reliability fix release resolving maximized app overlap when TopDeck launches at Windows startup.

## Bug Fixes
- **Fix Windows Startup AppBar Overlap:** `SHAppBarMessage(ABM_NEW, ...)` return status is now checked instead of assumed successful. Previously, if TopDeck launched before `explorer.exe` finished initializing its AppBar manager, TopDeck stopped retrying and maximized windows overlapped the bar until manually unpinned and re-pinned.
- **Register AppBar After Showing Window:** Ensures the bar window is shown before requesting AppBar space reservation at startup.
- **Handle `TaskbarCreated` Broadcast:** Automatically re-registers the AppBar and repositions the bar whenever Explorer finishes starting late or restarts.
- **Periodic Work-Area Self-Healing:** Checks every ~2 seconds while pinned, visible, and not fullscreen that the work area remains reserved (`wa.top` / `wa.bottom`) and transparently re-registers if Windows dropped the reservation.

## Verification
- `cargo test`: 15 passed, 0 failed.

## Full Changelog
https://github.com/amanansari12/TopDeck/compare/v1.2.1...v1.2.2
