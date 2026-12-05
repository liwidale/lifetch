use crate::collector::{CacheStatus, CollectStatus, CollectionResult};
use crate::render::color::{parse_color, style_bold_fg, style_fg, ColorMode};

pub fn print_bench(collected: &CollectionResult, render_ms: f64, mode: ColorMode) {
    let accent = parse_color("windows");
    let muted = parse_color("#9CA3AF");
    let ok = parse_color("#34D399");
    let warn = parse_color("#FBBF24");
    let crit = parse_color("#F87171");

    println!("{}", style_bold_fg("lifetch benchmark", accent, mode));
    println!(
        "{}",
        style_fg(
            "─────────────────────────────────────────────────────────",
            muted,
            mode
        )
    );
    println!(
        "{:<16} {:<10} {:<15} {:>10}",
        "Module", "Status", "Cache", "Time (ms)"
    );
    println!(
        "{}",
        style_fg(
            "─────────────────────────────────────────────────────────",
            muted,
            mode
        )
    );

    let mut rows: Vec<_> = collected.modules.values().collect();
    rows.sort_by(|a, b| {
        b.duration_ms
            .partial_cmp(&a.duration_ms)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    for item in rows {
        let status_txt = match item.status {
            CollectStatus::Ok => style_fg("OK", ok, mode),
            CollectStatus::Hidden => style_fg("HIDDEN", muted, mode),
            CollectStatus::Timeout => style_fg("TIMEOUT", crit, mode),
            CollectStatus::Unknown => style_fg("UNKNOWN", warn, mode),
        };
        let cache_txt = match item.cache_status {
            CacheStatus::Hit => "HIT",
            CacheStatus::Miss => "MISS",
            CacheStatus::StaleFallback => "STALE",
            CacheStatus::Disabled => "OFF",
        };
        let time_str = format!("{:>9.2}", item.duration_ms);
        let time_styled = if item.duration_ms > 200.0 {
            style_fg(&time_str, crit, mode)
        } else if item.duration_ms > 60.0 {
            style_fg(&time_str, warn, mode)
        } else {
            style_fg(&time_str, ok, mode)
        };
        // Pad raw visible status width manually so ANSI sequences keep columns aligned.
        let status_vis_len = match item.status {
            CollectStatus::Ok => 2,
            CollectStatus::Hidden => 6,
            CollectStatus::Timeout => 7,
            CollectStatus::Unknown => 7,
        };
        let status_pad = " ".repeat(10usize.saturating_sub(status_vis_len));
        println!(
            "{:<16} {}{} {:<15} {}",
            item.id, status_txt, status_pad, cache_txt, time_styled
        );
    }

    println!(
        "{}",
        style_fg(
            "─────────────────────────────────────────────────────────",
            muted,
            mode
        )
    );
    println!(
        "Collection (parallel): {:.2} ms | Render: {:.2} ms | Total: {:.2} ms",
        collected.total_ms,
        render_ms,
        collected.total_ms + render_ms
    );
}
