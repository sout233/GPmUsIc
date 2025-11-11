pub fn format_time(seconds: f64) -> String {
    let total_seconds = seconds.round() as u64;
    let minutes = total_seconds / 60;
    let secs = total_seconds % 60;
    format!("{}:{:02}", minutes, secs)
}
