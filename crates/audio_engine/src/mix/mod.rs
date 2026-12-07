//! Automix, the next version: study both songs, plan the transition like a
//! DJ would, then play it. Built on the current engine's pieces (tempo.rs,
//! the 3-band split and echo-out in dj.rs, the stretcher), with ideas from
//! LastWave's Automix: local analysis with a confidence gate, key and phrase
//! aware planning, lyric-aware vocal checks, a capped gain curve, loudness
//! matching.
//!
//! ```text
//!  old song's end ─┐                      ┌─ analysis::analyze ─┐
//!                  ├─ windows of sound ───┤                     ├─ plan::plan ─► render::Blender
//!  new song's start┘   + synced lyrics    └─ analysis::analyze ─┘
//! ```

pub mod analysis;
pub mod live;
pub mod plan;
pub mod render;

/// When the singer sings, from synced lyrics (LRC): each line from its time
/// to the next line, at most 7 s; an empty line ends the one before.
/// Returns (start, end) in frames relative to `window_ms` (where the
/// studied window starts in the song).
pub fn vocals_from_lrc(lrc: &str, window_ms: f64, sample_rate: u32) -> Vec<(f64, f64)> {
    let mut lines: Vec<(f64, bool)> = Vec::new();
    for line in lrc.lines() {
        let mut rest = line.trim_start_matches('\u{feff}').trim();
        let mut stamps = Vec::new();
        while let Some(tail) = rest.strip_prefix('[') {
            let Some(end) = tail.find(']') else { break };
            let tag = &tail[..end];
            rest = &tail[end + 1..];
            let mut parts = tag.splitn(2, ':');
            let (Some(m), Some(s)) = (parts.next(), parts.next()) else {
                continue;
            };
            if let (Ok(m), Ok(s)) = (m.trim().parse::<f64>(), s.trim().parse::<f64>()) {
                stamps.push((m * 60.0 + s) * 1000.0);
            }
        }
        // "🎵" or "♪" marks music without singing.
        let sung = rest.chars().any(char::is_alphanumeric);
        lines.extend(stamps.into_iter().map(|t| (t, sung)));
    }
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    let to_frames = |ms: f64| (ms - window_ms) / 1000.0 * sample_rate as f64;
    lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.1)
        .map(|(i, &(t, _))| {
            let next = lines.get(i + 1).map_or(t + 7000.0, |n| n.0);
            (to_frames(t), to_frames(next.min(t + 7000.0)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn lyrics_lines_become_singing_times() {
        let lrc = "[00:01.00] one\n[00:03.00] two\n[00:05.00]\n[00:20.00] three";
        let v = super::vocals_from_lrc(lrc, 1000.0, 1000);
        assert_eq!(v, vec![(0.0, 2000.0), (2000.0, 4000.0), (19000.0, 26000.0)]);
    }
}
