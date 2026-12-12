//! Frame formats offered when creating a project.

pub struct Aspect {
    pub label: &'static str,
    pub hint: &'static str,
    /// Width / height of the little preview rectangle.
    pub ratio: f32,
    pub sizes: &'static [(&'static str, u32, u32)],
}

pub const ASPECTS: [Aspect; 7] = [
    Aspect {
        label: "16:9",
        hint: "Widescreen · TV, YouTube",
        ratio: 16.0 / 9.0,
        sizes: &[("HD 720", 1280, 720), ("Full HD", 1920, 1080), ("QHD 1440", 2560, 1440), ("UHD 4K", 3840, 2160), ("8K", 7680, 4320)],
    },
    Aspect {
        label: "9:16",
        hint: "Vertical · Reels, TikTok, Shorts",
        ratio: 9.0 / 16.0,
        sizes: &[("720 × 1280", 720, 1280), ("1080 × 1920", 1080, 1920), ("2160 × 3840", 2160, 3840)],
    },
    Aspect { label: "1:1", hint: "Square · feed posts", ratio: 1.0, sizes: &[("1080 × 1080", 1080, 1080), ("2160 × 2160", 2160, 2160)] },
    Aspect { label: "4:5", hint: "Portrait · feed posts", ratio: 0.8, sizes: &[("1080 × 1350", 1080, 1350), ("2160 × 2700", 2160, 2700)] },
    Aspect { label: "4:3", hint: "Classic TV / archive", ratio: 4.0 / 3.0, sizes: &[("1440 × 1080", 1440, 1080), ("2880 × 2160", 2880, 2160)] },
    Aspect { label: "17:9", hint: "DCI cinema", ratio: 2048.0 / 1080.0, sizes: &[("2K DCI", 2048, 1080), ("4K DCI", 4096, 2160)] },
    Aspect {
        label: "21:9",
        hint: "Cinemascope / ultrawide",
        ratio: 2.37,
        sizes: &[("2560 × 1080", 2560, 1080), ("3440 × 1440", 3440, 1440), ("5120 × 2160", 5120, 2160)],
    },
];

/// (label, numerator, denominator)
pub const RATES: [(&str, u32, u32); 10] = [
    ("23.976", 24000, 1001),
    ("24", 24, 1),
    ("25", 25, 1),
    ("29.97", 30000, 1001),
    ("30", 30, 1),
    ("48", 48, 1),
    ("50", 50, 1),
    ("59.94", 60000, 1001),
    ("60", 60, 1),
    ("120", 120, 1),
];

/// Reduced aspect ratio of a size, e.g. `16:9` (or `2.37:1`).
pub fn ratio_label(w: u32, h: u32) -> String {
    fn gcd(a: u32, b: u32) -> u32 {
        if b == 0 { a } else { gcd(b, a % b) }
    }
    let g = gcd(w, h).max(1);
    let (a, b) = (w / g, h / g);
    if a > 40 || b > 40 { format!("{:.2}:1", w as f32 / h.max(1) as f32) } else { format!("{a}:{b}") }
}
