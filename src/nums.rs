pub fn human_readable(size: u64) -> String {
    let units = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    let mut idx = 0;
    let mut float_size = size as f64;

    while float_size >= 1024.0 && idx < units.len() - 1 {
        float_size /= 1024.0;
        idx += 1;
    }

    if idx == 0 {
        format!("{} {}", size, units[idx])
    } else {
        format!("{:.2} {}", float_size, units[idx])
    }
}

pub fn format_time(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let seconds = seconds % 60;
    format!("{hours:02}:{minutes:02}:{seconds:02}")
}

/// Input bytes minus output bytes. Signed so a larger output cannot wrap.
pub fn size_delta(input: u64, output: u64) -> i128 {
    i128::from(input) - i128::from(output)
}

pub fn format_signed_size(delta: i128) -> String {
    let abs = u64::try_from(delta.unsigned_abs()).unwrap_or(u64::MAX);
    let text = human_readable(abs);
    if delta < 0 { format!("-{text}") } else { text }
}

/// Floor of `delta / input * 100`. Zero when nothing was read.
pub fn saved_percent(input: u64, delta: i128) -> i128 {
    if input == 0 {
        return 0;
    }
    let input = i128::from(input);
    let scaled = delta * 100;
    let mut quot = scaled / input;
    let rem = scaled % input;
    if rem != 0 && scaled < 0 {
        quot -= 1;
    }
    quot
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_time_splits_hours_minutes_seconds() {
        assert_eq!(format_time(0), "00:00:00");
        assert_eq!(format_time(3661), "01:01:01");
    }

    #[test]
    fn size_delta_does_not_wrap() {
        assert_eq!(size_delta(u64::MAX, 0), i128::from(u64::MAX));
        assert_eq!(size_delta(100, 150), -50);
        assert_ne!(i128::from(100u64.wrapping_sub(150)), size_delta(100, 150));
        assert_eq!(format_signed_size(-50), format!("-{}", human_readable(50)));
        assert_eq!(format_signed_size(50), human_readable(50));
        assert_eq!(saved_percent(3, -1), -34);
        assert_eq!(saved_percent(0, -1), 0);
    }
}
