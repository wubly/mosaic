pub fn fmt_secs(secs: f64) -> String {
    let total = if secs.is_finite() {
        secs.floor().max(0.0) as u64
    } else {
        0
    };
    format!("{}:{:02}", total / 60, total % 60)
}

pub fn fmt_ms(ms: u64) -> String {
    fmt_secs((ms / 1000) as f64)
}

pub fn hm(seconds: f64) -> String {
    let seconds = seconds.max(0.0) as u64;
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

pub fn ago(at_ms: i64, now_ms: i64) -> String {
    let seconds = (now_ms - at_ms) as f64 / 1000.0;
    if seconds < 60.0 {
        "just now".into()
    } else if seconds < 3600.0 {
        format!("{} min ago", (seconds / 60.0).floor())
    } else if seconds < 86400.0 {
        format!("{} h ago", (seconds / 3600.0).floor())
    } else {
        format!("{} d ago", (seconds / 86400.0).floor())
    }
}

#[cfg(test)]
#[path = "../tests/unit/format.rs"]
mod tests;
