use crate::state::{AppState, HitAction, PopoverAction, RectF};
use crate::ui::canvas::{rgb_a, rgba_t, LayeredCanvas, TextAlign};

pub(super) fn render_datetime_popover(canvas: &LayeredCanvas, state: &mut AppState, w: f32) {
    let theme = state.settings.resolve_theme();
    let text_col = rgb_a(theme.text_rgb, 0.96);
    let muted_col = rgb_a(theme.muted_rgb, 0.85);
    let chip_col = rgba_t(theme.inner_chip_rgba);
    let accent_col = rgb_a(theme.accent_rgb, 1.0);
    let month_name = match state.cal_month {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        _ => "December",
    };

    canvas.draw_text(
        &format!("{} {}", month_name, state.cal_year),
        18.0,
        14.0,
        150.0,
        24.0,
        &canvas.fmt_bold,
        TextAlign::Left,
        text_col,
    );

    let prev_m = RectF {
        x: w - 122.0,
        y: 14.0,
        w: 24.0,
        h: 24.0,
    };
    let today_btn = RectF {
        x: w - 94.0,
        y: 14.0,
        w: 50.0,
        h: 24.0,
    };
    let next_m = RectF {
        x: w - 40.0,
        y: 14.0,
        w: 24.0,
        h: 24.0,
    };

    canvas.fill_circle(prev_m.x + 12.0, prev_m.y + 12.0, 12.0, chip_col);
    canvas.draw_text(
        "<",
        prev_m.x,
        prev_m.y,
        prev_m.w,
        prev_m.h,
        &canvas.fmt_semi,
        TextAlign::Center,
        text_col,
    );

    canvas.fill_round_rect(
        today_btn.x,
        today_btn.y,
        today_btn.w,
        today_btn.h,
        12.0,
        rgb_a(theme.accent_rgb, 0.20),
    );
    canvas.draw_text(
        "Today",
        today_btn.x,
        today_btn.y,
        today_btn.w,
        today_btn.h,
        &canvas.fmt_small,
        TextAlign::Center,
        accent_col,
    );

    canvas.fill_circle(next_m.x + 12.0, next_m.y + 12.0, 12.0, chip_col);
    canvas.draw_text(
        ">",
        next_m.x,
        next_m.y,
        next_m.w,
        next_m.h,
        &canvas.fmt_semi,
        TextAlign::Center,
        text_col,
    );

    state.popover_actions.push(HitAction {
        rect: prev_m,
        action: PopoverAction::CalendarPrevMonth,
    });
    state.popover_actions.push(HitAction {
        rect: today_btn,
        action: PopoverAction::CalendarToday,
    });
    state.popover_actions.push(HitAction {
        rect: next_m,
        action: PopoverAction::CalendarNextMonth,
    });

    let cell_w = (w - 32.0) / 7.0;
    let headers = ["M", "T", "W", "T", "F", "S", "S"];
    for (i, h) in headers.iter().enumerate() {
        canvas.draw_text(
            h,
            16.0 + i as f32 * cell_w,
            46.0,
            cell_w,
            18.0,
            &canvas.fmt_small,
            TextAlign::Center,
            muted_col,
        );
    }

    let first_dow = first_weekday_monday0(state.cal_year, state.cal_month); // 0=Mon..6=Sun
    let days = days_in_month(state.cal_year, state.cal_month);
    for d in 1..=days {
        let slot = first_dow + (d - 1);
        let col = slot % 7;
        let row = slot / 7;
        let cx = 16.0 + col as f32 * cell_w;
        let cy = 68.0 + row as f32 * 25.0;
        let is_today = state.cal_year == state.today_year
            && state.cal_month == state.today_month
            && d == state.today_day;

        if is_today {
            canvas.fill_circle(cx + cell_w * 0.5, cy + 12.0, 11.5, accent_col);
        }
        canvas.draw_text(
            &d.to_string(),
            cx,
            cy,
            cell_w,
            24.0,
            &canvas.fmt_regular,
            TextAlign::Center,
            if is_today {
                rgb_a(theme.dark_on_accent, 1.0)
            } else {
                rgb_a(theme.text_rgb, 0.90)
            },
        );
    }

    // Bottom Time Format toggle (12h AM/PM | 24h)
    let border_col = rgba_t(theme.border_rgba);
    let fy = 224.0;
    canvas.draw_line(18.0, fy - 4.0, w - 18.0, fy - 4.0, 1.0, border_col);
    canvas.draw_text(
        "Time Format",
        18.0,
        fy + 3.0,
        120.0,
        26.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );
    let opts = [(false, "12h"), (true, "24h")];
    for (idx, (is_24, label)) in opts.iter().enumerate() {
        let btn_w = 50.0;
        let br = RectF {
            x: w - 18.0 - (2.0 - idx as f32) * btn_w - (1.0 - idx as f32) * 6.0,
            y: fy + 4.0,
            w: btn_w,
            h: 24.0,
        };
        let active = state.settings.behavior.clock_24h == *is_24;
        canvas.fill_round_rect(
            br.x,
            br.y,
            br.w,
            br.h,
            12.0,
            if active { accent_col } else { chip_col },
        );
        if !active {
            canvas.stroke_round_rect(br.x, br.y, br.w, br.h, 12.0, 1.0, border_col);
        }
        canvas.draw_text(
            label,
            br.x,
            br.y,
            br.w,
            br.h,
            &canvas.fmt_small,
            TextAlign::Center,
            if active {
                rgb_a(theme.dark_on_accent, 1.0)
            } else {
                text_col
            },
        );
        state.popover_actions.push(HitAction {
            rect: br,
            action: PopoverAction::SettingsPickClockFormat(*is_24),
        });
    }
}

fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0)
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(y) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

fn first_weekday_monday0(y: i32, m: u32) -> u32 {
    // Sakamoto's algorithm (0=Sun..6=Sat -> convert to 0=Mon..6=Sun)
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let yy = if m < 3 { y - 1 } else { y };
    let sun0 = (yy + yy / 4 - yy / 100 + yy / 400 + t[(m - 1) as usize] + 1).rem_euclid(7) as u32;
    (sun0 + 6) % 7
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_math_is_accurate() {
        assert!(is_leap(2000));
        assert!(is_leap(2024));
        assert!(!is_leap(1900));
        assert!(!is_leap(2025));

        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2025, 2), 28);
        assert_eq!(days_in_month(2026, 4), 30);
        assert_eq!(days_in_month(2026, 12), 31);

        // 2024-01-01 was Monday (0), 2026-12-01 is Tuesday (1), 2026-11-01 is Sunday (6)
        assert_eq!(first_weekday_monday0(2024, 1), 0);
        assert_eq!(first_weekday_monday0(2026, 12), 1);
        assert_eq!(first_weekday_monday0(2026, 11), 6);
    }
}
