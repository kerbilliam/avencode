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

pub fn format_time(mut seconds: u64) -> String {
    let mut hours = 0;
    let mut minutes = 0;
    
    while seconds >= 60 {
        minutes += 1;
        seconds -= 60;        
        
        if minutes >= 60 {
            hours += 1;
            minutes -= 60;
        }
    }
    
    format!("{:02}:{:02}:{:02}", hours, minutes, seconds)
}