# TopDeck v1.2.1 — Release Notes

A focused polish and bug-fix release improving clock formatting, bar pill sizing, and low-battery alert behavior.

## What's New
- **12-Hour (AM/PM) & 24-Hour Clock Toggle:** Switch between `12h` (with `AM`/`PM`) and `24h` time formats directly from the **Calendar popover** or **Settings → Behavior**. Your choice persists automatically across restarts (`beh_clock_24h`).
- **Adaptable Pill Sizing with DirectWrite:** Both the **Clock pill** and the **Middle Island active app name** now measure exact rendered text width via DirectWrite instead of using fixed/estimated character widths—keeping spacing snug and balanced across all fonts, themes, and app names (such as narrower names like `Antigravity`).

## Fixes & Improvements
- **Standalone Top-Right Low-Battery Alert:** When the taskbar is hidden or unpinned, the low-battery alert now appears on its own in the **top-right corner** instead of forcing the entire taskbar open (and unpinned bars can still auto-hide cleanly during the alert).
- **Exact Threshold Triggering (`<=`):** Low-battery alerts now trigger at the configured threshold (e.g., `30%` fires at `30%` instead of waiting for `29%`).
- **Pending Alert Retry & Hover Protection:** Alerts deferred by fullscreen apps or pinned popovers stay armed and trigger as soon as those clear, and hovering bar pills no longer accidentally dismisses an active battery alert.
- **Settings UI Polish:** Updated the **Low Battery Alert** description to reflect threshold triggering and added the **Clock Format** (`12h` | `24h`) row in **Settings → Behavior**.

## Verification
- `cargo test`: 15 passed, 0 failed (including `12h`/`24h` formatting and settings roundtrip tests).

## Full Changelog
https://github.com/amanansari12/TopDeck/compare/v1.2.0...v1.2.1
