//! `.splicemarks`: the markers of one timeline as plain text, one per line,
//! so they read and diff well (e.g. in git).
//!
//! ```text
//! # Splice markers 1
//! rate 30000/1001
//! 00:00:05:00	Intro ends
//! 00:01:12:14	Drone shot
//! ```
//!
//! `rate` gives the frame rate of the timecodes (frames counted at the
//! nominal rate, no drop-frame); then timecode, a tab and the name. Lines
//! starting with `#` and empty lines are ignored.

use crate::marker::Marker;
use crate::FrameRate;

pub const EXTENSION: &str = "splicemarks";
const HEADER: &str = "# Splice markers 1";

pub fn encode(markers: &[Marker], rate: FrameRate) -> String {
    let mut s = format!("{HEADER}\nrate {}/{}\n", rate.num, rate.den);
    for m in markers {
        let name = m.name.replace(['\t', '\n', '\r'], " ");
        s.push_str(&format!("{}\t{name}\n", crate::Timecode::format(m.frame, rate, 0)));
    }
    s
}

pub fn decode(text: &str) -> Result<Vec<Marker>, String> {
    let mut fps = 25i64;
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = || format!("line {}: {line}", n + 1);
        if let Some(r) = line.strip_prefix("rate ") {
            let (a, b) = r.trim().split_once('/').ok_or_else(bad)?;
            let rate = FrameRate::new(a.parse().map_err(|_| bad())?, b.parse().map_err(|_| bad())?);
            fps = rate.nominal();
            continue;
        }
        let (tc, name) = line.split_once('\t').unwrap_or((line, ""));
        let parts: Vec<i64> = tc.split(':').map(|p| p.parse()).collect::<Result<_, _>>().map_err(|_| bad())?;
        let [h, m, s, f] = parts[..] else { return Err(bad()) };
        out.push(Marker { frame: ((h * 60 + m) * 60 + s) * fps + f, name: name.to_string() });
    }
    out.sort_by_key(|m| m.frame);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let rate = FrameRate::new(30000, 1001);
        let m = vec![Marker { frame: 5 * 30, name: "Intro\tends".into() }, Marker { frame: 3600 * 30 + 7, name: "Late".into() }];
        let text = encode(&m, rate);
        assert!(text.contains("00:00:05:00\tIntro ends\n"), "{text}");
        let back = decode(&text).unwrap();
        assert_eq!(back[1].frame, 3600 * 30 + 7);
        assert_eq!(back[0].name, "Intro ends");
        assert!(decode("rate 25/1\nnot a timecode\tx").is_err());
    }
}
