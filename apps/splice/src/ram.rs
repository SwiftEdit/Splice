//! How much RAM the frame cache may use: common sizes up to 80 % of the
//! installed memory.

/// The cache never takes more than this share of the installed RAM.
const MAX_SHARE: f64 = 0.8;

/// Common sizes in GB, smallest first.
const STOPS: &[f32] = &[0.25, 0.5, 1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0, 24.0, 32.0, 48.0, 64.0, 96.0, 128.0, 192.0, 256.0, 384.0, 512.0];

/// Installed RAM in GB (read once; 8 GB if unknown).
pub fn installed_gb() -> f64 {
    static GB: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *GB.get_or_init(|| {
        let bytes = sysinfo::System::new().map(|mut s| {
            s.refresh_memory();
            s.total_memory()
        });
        match bytes {
            Ok(b) if b > 0 => b as f64 / (1u64 << 30) as f64,
            _ => 8.0,
        }
    })
}

/// The sizes the slider offers: every common size up to 80 % of the RAM.
pub fn stops() -> Vec<f32> {
    stops_for(installed_gb())
}

fn stops_for(installed: f64) -> Vec<f32> {
    let max = installed * MAX_SHARE;
    let v: Vec<f32> = STOPS.iter().copied().filter(|&g| g as f64 <= max).collect();
    if v.is_empty() { vec![STOPS[0]] } else { v }
}

/// Index of the stop nearest to `gb` (nearest on a log scale).
pub fn nearest(stops: &[f32], gb: f32) -> usize {
    let d = |s: f32| (s.ln() - gb.max(0.01).ln()).abs();
    (0..stops.len()).min_by(|&a, &b| d(stops[a]).total_cmp(&d(stops[b]))).unwrap_or(0)
}

/// `gb` limited to the largest allowed size.
pub fn clamp(gb: f32) -> f32 {
    let s = stops();
    gb.clamp(s[0], *s.last().unwrap())
}

/// "256 MB", "512 MB", "2 GB".
pub fn label(gb: f32) -> String {
    if gb < 1.0 { format!("{} MB", (gb * 1024.0).round()) } else { format!("{gb} GB") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_stay_under_80_percent() {
        assert_eq!(*stops_for(16.0).last().unwrap(), 12.0);
        assert_eq!(*stops_for(32.0).last().unwrap(), 24.0);
        assert_eq!(*stops_for(64.0).last().unwrap(), 48.0);
        assert_eq!(stops_for(0.1), vec![0.25]);
        let s = stops_for(32.0);
        assert_eq!(s[nearest(&s, 1.96)], 2.0);
        assert_eq!(label(0.5), "512 MB");
        assert_eq!(label(4.0), "4 GB");
    }
}
