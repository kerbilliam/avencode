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