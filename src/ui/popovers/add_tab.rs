use crate::state::{AddTabFilter, AppState, AppTab, HitAction, PopoverAction, RectF};
use crate::ui::canvas::{rgb_a, rgba, rgba_t, LayeredCanvas, TextAlign};
use crate::ui::format::truncate_str;
use crate::ui::widgets::{draw_scrollbar, push_clipped_hit};

pub(super) fn render_add_tab_popover(canvas: &LayeredCanvas, state: &mut AppState, w: f32) {
    let theme = state.settings.resolve_theme();
    let text_col = rgb_a(theme.text_rgb, 0.96);
    let muted_col = rgb_a(theme.muted_rgb, 0.84);
    let chip_col = rgba_t(theme.inner_chip_rgba);
    let border_col = rgba_t(theme.border_rgba);
    let track_col = rgba_t(theme.track_rgba);
    let accent_col = rgb_a(theme.accent_rgb, 1.0);
    let accent2_col = rgb_a(theme.accent2_rgb, 1.0);

    let pinned_count = state.open_tabs.iter().filter(|t| t.pinned).count();
    let running_count = state.open_tabs.iter().filter(|t| t.is_open).count();

    // 1. Header + Filter Chips (All | Pinned | Open)
    canvas.draw_text(
        "Pin & Launch Apps",
        16.0,
        12.0,
        156.0,
        18.0,
        &canvas.fmt_semi,
        TextAlign::Left,
        text_col,
    );
    canvas.draw_text(
        &format!("{} pinned · {} running", pinned_count, running_count),
        16.0,
        29.0,
        160.0,
        15.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );

    let seg_x = w - 166.0;
    let seg_y = 14.0;
    let seg_w = 150.0;
    let seg_h = 26.0;
    canvas.fill_round_rect(seg_x, seg_y, seg_w, seg_h, 13.0, chip_col);
    canvas.stroke_round_rect(seg_x, seg_y, seg_w, seg_h, 13.0, 1.0, border_col);
    let filters = [
        (AddTabFilter::All, "All"),
        (AddTabFilter::Pinned, "Pinned"),
        (AddTabFilter::Open, "Open"),
    ];
    let f_w = (seg_w - 4.0) / 3.0;
    for (i, (fk, label)) in filters.iter().enumerate() {
        let fr = RectF {
            x: seg_x + 2.0 + i as f32 * f_w,
            y: seg_y + 2.0,
            w: f_w,
            h: seg_h - 4.0,
        };
        let active = state.add_tab_filter == *fk;
        if active {
            canvas.fill_round_rect(fr.x, fr.y, fr.w, fr.h, 11.0, accent_col);
        }
        canvas.draw_text(
            label,
            fr.x,
            fr.y,
            fr.w,
            fr.h,
            &canvas.fmt_small,
            TextAlign::Center,
            if active {
                rgb_a(theme.dark_on_accent, 1.0)
            } else {
                muted_col
            },
        );
        state.popover_actions.push(HitAction {
            rect: fr,
            action: PopoverAction::AddTabFilterSelect(*fk),
        });
    }

    // 2. Interactive Search Box
    let sb = RectF {
        x: 14.0,
        y: 52.0,
        w: w - 28.0,
        h: 30.0,
    };
    let input_bg = if theme.is_light {
        rgba(255, 255, 255, 0.92)
    } else {
        rgba(6, 9, 17, 0.88)
    };
    let has_q = !state.add_tab_search.is_empty();
    canvas.fill_round_rect(sb.x, sb.y, sb.w, sb.h, 10.0, input_bg);
    canvas.stroke_round_rect(
        sb.x,
        sb.y,
        sb.w,
        sb.h,
        10.0,
        if state.add_tab_search_focused || has_q {
            1.4
        } else {
            1.0
        },
        if state.add_tab_search_focused || has_q {
            accent_col
        } else {
            border_col
        },
    );
    // Magnifying glass icon
    canvas.stroke_circle(sb.x + 14.0, sb.y + 14.0, 4.2, 1.3, muted_col);
    canvas.draw_line(
        sb.x + 17.0,
        sb.y + 17.0,
        sb.x + 20.5,
        sb.y + 20.5,
        1.4,
        muted_col,
    );
    let show_caret = state.add_tab_search_focused && state.caret_visible;
    let query_disp = if !has_q {
        if state.add_tab_search_focused {
            if show_caret {
                "|".to_string()
            } else {
                String::new()
            }
        } else {
            "Search installed apps or .exe…".to_string()
        }
    } else {
        let shown = truncate_str(&state.add_tab_search, 30);
        if show_caret {
            format!("{shown}|")
        } else {
            shown
        }
    };
    canvas.draw_text(
        &query_disp,
        sb.x + 28.0,
        sb.y,
        sb.w - if has_q { 58.0 } else { 38.0 },
        sb.h,
        &canvas.fmt_regular,
        TextAlign::Left,
        if !has_q && !state.add_tab_search_focused {
            muted_col
        } else {
            text_col
        },
    );
    let focus_w = if has_q { sb.w - 30.0 } else { sb.w };
    state.popover_actions.push(HitAction {
        rect: RectF {
            x: sb.x,
            y: sb.y,
            w: focus_w,
            h: sb.h,
        },
        action: PopoverAction::FocusAddTabSearch,
    });
    if has_q {
        let clr = RectF {
            x: sb.x + sb.w - 28.0,
            y: sb.y + 3.0,
            w: 24.0,
            h: 24.0,
        };
        canvas.fill_circle(clr.x + 12.0, clr.y + 12.0, 9.0, chip_col);
        canvas.draw_text(
            "×",
            clr.x,
            clr.y,
            clr.w,
            clr.h,
            &canvas.fmt_small,
            TextAlign::Center,
            muted_col,
        );
        state.popover_actions.push(HitAction {
            rect: clr,
            action: PopoverAction::ClearAddTabSearch,
        });
    }

    // 3. Build Filtered & Grouped Rows (true pinned state from open_tabs ONLY)
    let q_low = state.add_tab_search.trim().to_ascii_lowercase();
    let matches_q = |name: &str, exe: &str, src: &str| -> bool {
        if q_low.is_empty() {
            return true;
        }
        name.to_ascii_lowercase().contains(&q_low)
            || exe.to_ascii_lowercase().contains(&q_low)
            || src.to_ascii_lowercase().contains(&q_low)
    };

    struct RowItem {
        tab: AppTab,
        subtitle: String,
        actually_pinned: bool,
        action: PopoverAction,
    }

    let mut pinned_rows: Vec<RowItem> = Vec::new();
    let mut running_rows: Vec<RowItem> = Vec::new();
    let mut avail_rows: Vec<RowItem> = Vec::new();

    for tab in &state.open_tabs {
        let src = if tab.is_open { "Running" } else { "Pinned" };
        if !matches_q(&tab.name, &tab.exe_name, src) {
            continue;
        }
        if tab.pinned {
            if state.add_tab_filter == AddTabFilter::Open && !tab.is_open {
                continue;
            }
            pinned_rows.push(RowItem {
                subtitle: if tab.is_open {
                    format!("Running · {}", tab.exe_name)
                } else {
                    tab.exe_name.clone()
                },
                actually_pinned: true,
                action: PopoverAction::TogglePinTab(tab.id),
                tab: tab.clone(),
            });
        } else if tab.is_open && state.add_tab_filter != AddTabFilter::Pinned {
            running_rows.push(RowItem {
                subtitle: format!("Running · {}", tab.exe_name),
                actually_pinned: false,
                action: PopoverAction::TogglePinTab(tab.id),
                tab: tab.clone(),
            });
        }
    }

    if state.add_tab_filter == AddTabFilter::All {
        for tab in &state.extra_catalog {
            let already = state
                .open_tabs
                .iter()
                .any(|t| t.exe_name.eq_ignore_ascii_case(&tab.exe_name));
            if already || !matches_q(&tab.name, &tab.exe_name, "Suggested") {
                continue;
            }
            let mut copy = tab.clone();
            copy.pinned = false;
            avail_rows.push(RowItem {
                subtitle: format!("Suggested · {}", copy.exe_name),
                actually_pinned: false,
                action: PopoverAction::TogglePinTab(copy.id),
                tab: copy,
            });
        }

        for (idx, entry) in state.installed_apps.iter().enumerate() {
            let already_open_or_pinned = state.open_tabs.iter().any(|t| {
                t.launch_cmd.eq_ignore_ascii_case(&entry.launch_cmd)
                    || t.name.eq_ignore_ascii_case(&entry.name)
            });
            let already_extra = state.extra_catalog.iter().any(|t| {
                t.name.eq_ignore_ascii_case(&entry.name)
                    || t.exe_name.eq_ignore_ascii_case(&entry.exe_name)
            });
            if already_open_or_pinned
                || already_extra
                || !matches_q(&entry.name, &entry.exe_name, entry.source)
            {
                continue;
            }
            avail_rows.push(RowItem {
                subtitle: entry.source.to_string(),
                actually_pinned: false,
                action: PopoverAction::PinInstalledApp(idx),
                tab: AppTab {
                    id: 900_000 + idx as u32,
                    name: entry.name.clone(),
                    exe_name: entry.exe_name.clone(),
                    launch_cmd: entry.launch_cmd.clone(),
                    launch_args: String::new(),
                    icon: entry.icon,
                    accent_rgb: entry.accent_rgb,
                    pinned: false,
                    is_open: false,
                    hwnd: None,
                    window_title: String::new(),
                },
            });
        }
    }

    let list_top = 92.0;
    let list_h = 264.0;
    let list_bot = list_top + list_h;
    let row_h = 38.0;
    let row_gap = 5.0;
    let hdr_h = 18.0;

    let mut content_h = 0.0;
    let groups: [(&str, &[RowItem]); 3] = [
        ("PINNED TO DOCK", &pinned_rows),
        ("RUNNING (UNPINNED)", &running_rows),
        ("INSTALLED & SUGGESTED", &avail_rows),
    ];
    for (_, items) in groups {
        if !items.is_empty() {
            content_h += hdr_h + items.len() as f32 * (row_h + row_gap) + 6.0;
        }
    }
    let max_scroll = (content_h - list_h).max(0.0);
    state.add_tab_scroll_y = state.add_tab_scroll_y.clamp(0.0, max_scroll);
    let scroll_y = state.add_tab_scroll_y;

    if content_h <= 0.0 {
        canvas.draw_text(
            "No matching apps found",
            16.0,
            list_top + 72.0,
            w - 32.0,
            20.0,
            &canvas.fmt_semi,
            TextAlign::Center,
            text_col,
        );
        canvas.draw_text(
            if state.installed_apps_loaded {
                "Try Browse & Pin Custom App below"
            } else {
                "Scanning installed Start Menu apps…"
            },
            16.0,
            list_top + 96.0,
            w - 32.0,
            18.0,
            &canvas.fmt_small,
            TextAlign::Center,
            muted_col,
        );
    } else {
        canvas.push_clip(10.0, list_top, w - 20.0, list_h);
        let mut cur_y = list_top - scroll_y;
        for (title, items) in groups {
            if items.is_empty() {
                continue;
            }
            if cur_y + hdr_h >= list_top - 4.0 && cur_y <= list_bot + 4.0 {
                canvas.draw_text(
                    title,
                    18.0,
                    cur_y,
                    w - 72.0,
                    hdr_h,
                    &canvas.fmt_small,
                    TextAlign::Left,
                    muted_col,
                );
                canvas.draw_text(
                    &items.len().to_string(),
                    w - 54.0,
                    cur_y,
                    36.0,
                    hdr_h,
                    &canvas.fmt_small,
                    TextAlign::Right,
                    muted_col,
                );
            }
            cur_y += hdr_h + 2.0;

            for item in items {
                if cur_y + row_h < list_top - 4.0 || cur_y > list_bot + 4.0 {
                    cur_y += row_h + row_gap;
                    continue;
                }
                let row = RectF {
                    x: 14.0,
                    y: cur_y,
                    w: w - 28.0,
                    h: row_h,
                };
                canvas.fill_round_rect(
                    row.x,
                    row.y,
                    row.w,
                    row.h,
                    11.0,
                    if item.actually_pinned {
                        rgb_a(theme.accent_rgb, 0.13)
                    } else {
                        chip_col
                    },
                );
                canvas.stroke_round_rect(
                    row.x,
                    row.y,
                    row.w,
                    row.h,
                    11.0,
                    1.0,
                    if item.actually_pinned {
                        rgb_a(theme.accent_rgb, 0.40)
                    } else {
                        border_col
                    },
                );
                let (r, g, b) = item.tab.accent_rgb;
                canvas.draw_tab_icon(
                    &item.tab,
                    row.x + 20.0,
                    row.y + row.h * 0.5,
                    19.0,
                    if item.tab.is_open || item.actually_pinned {
                        1.0
                    } else {
                        0.88
                    },
                    rgba(r, g, b, 1.0),
                );
                if item.tab.is_open {
                    canvas.fill_circle(
                        row.x + 27.5,
                        row.y + row.h * 0.5 + 7.5,
                        2.5,
                        accent2_col,
                    );
                }
                canvas.draw_text(
                    &truncate_str(&item.tab.name, 22),
                    row.x + 38.0,
                    row.y + 4.0,
                    row.w - 110.0,
                    16.0,
                    &canvas.fmt_semi,
                    TextAlign::Left,
                    text_col,
                );
                canvas.draw_text(
                    &truncate_str(&item.subtitle, 28),
                    row.x + 38.0,
                    row.y + 20.0,
                    row.w - 110.0,
                    14.0,
                    &canvas.fmt_small,
                    TextAlign::Left,
                    muted_col,
                );
                let badge_w = 56.0;
                let bx = row.x + row.w - badge_w - 8.0;
                let by = row.y + (row.h - 22.0) * 0.5;
                canvas.fill_round_rect(
                    bx,
                    by,
                    badge_w,
                    22.0,
                    11.0,
                    if item.actually_pinned {
                        accent_col
                    } else {
                        track_col
                    },
                );
                canvas.draw_text(
                    if item.actually_pinned {
                        "Pinned"
                    } else {
                        "+ Pin"
                    },
                    bx,
                    by,
                    badge_w,
                    22.0,
                    &canvas.fmt_small,
                    TextAlign::Center,
                    if item.actually_pinned {
                        rgb_a(theme.dark_on_accent, 1.0)
                    } else {
                        text_col
                    },
                );
                push_clipped_hit(
                    &mut state.popover_actions,
                    row,
                    item.action,
                    list_top,
                    list_bot,
                );
                cur_y += row_h + row_gap;
            }
            cur_y += 4.0;
        }
        canvas.pop_clip();

        draw_scrollbar(
            canvas,
            w,
            list_top,
            list_h,
            content_h,
            scroll_y,
            max_scroll,
            track_col,
            theme.accent_rgb,
        );
    }

    // 4. Custom App Picker Footer
    canvas.draw_line(14.0, 364.0, w - 14.0, 364.0, 1.0, border_col);
    let custom_r = RectF {
        x: 14.0,
        y: 372.0,
        w: w - 28.0,
        h: 28.0,
    };
    canvas.fill_round_rect(
        custom_r.x,
        custom_r.y,
        custom_r.w,
        custom_r.h,
        12.0,
        rgb_a(theme.accent_rgb, 0.14),
    );
    canvas.stroke_round_rect(
        custom_r.x,
        custom_r.y,
        custom_r.w,
        custom_r.h,
        12.0,
        1.0,
        rgb_a(theme.accent_rgb, 0.45),
    );
    canvas.draw_text(
        if state.picking_custom_app {
            "Waiting for file picker…"
        } else {
            "+ Browse & Pin Custom App (.exe / .lnk)"
        },
        custom_r.x,
        custom_r.y,
        custom_r.w,
        custom_r.h,
        &canvas.fmt_semi,
        TextAlign::Center,
        accent_col,
    );
    state.popover_actions.push(HitAction {
        rect: custom_r,
        action: PopoverAction::BrowseCustomApp,
    });
    canvas.draw_text(
        "Right-click any bar icon to quickly pin / unpin",
        14.0,
        403.0,
        w - 28.0,
        14.0,
        &canvas.fmt_small,
        TextAlign::Center,
        muted_col,
    );
}
