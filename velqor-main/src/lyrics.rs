use std::str::FromStr;

/// A single timed lyric line.
#[derive(Clone, Debug)]
pub struct LyricLine {
    pub time: f64,
    pub text: String,
}

/// Parsed lyrics. `timed` is true when the body contained LRC timestamps.
#[derive(Clone, Debug, Default)]
pub struct ParsedLyrics {
    pub timed: bool,
    pub lines: Vec<LyricLine>,
    /// Plain body kept for display when there are no timestamps.
    pub plain: String,
}

impl ParsedLyrics {
    pub fn parse(body: &str) -> Self {
        let mut lines: Vec<LyricLine> = Vec::new();
        let mut plain = String::new();
        let mut any_timed = false;
        // Tag LRC `[offset:+500]`: em ms; positivo = a letra aparece mais cedo.
        let mut offset = 0.0_f64;
        for raw in body.lines() {
            let line = raw.trim_end();
            if line.trim().is_empty() {
                continue;
            }
            // Collect LRC time tags at the start: [mm:ss.xx] or [mm:ss:xx].
            let mut rest = line.trim_start();
            if let Some(v) = rest
                .strip_prefix("[offset:")
                .and_then(|r| r.split(']').next())
            {
                if let Ok(ms) = v.trim().parse::<f64>() {
                    offset = ms / 1000.0;
                }
                continue;
            }
            let mut times: Vec<f64> = Vec::new();
            while rest.starts_with('[') {
                let Some(end) = rest.find(']') else { break };
                let tag = &rest[1..end];
                if let Some(t) = parse_time(tag) {
                    times.push(t);
                    rest = rest[end + 1..].trim_start();
                } else {
                    // Metadata tag like [ti:...] or [ar:...]: keep as plain.
                    break;
                }
            }
            if !times.is_empty() {
                any_timed = true;
                for t in times {
                    lines.push(LyricLine {
                        time: t,
                        text: rest.to_string(),
                    });
                }
            } else {
                plain.push_str(line);
                plain.push('\n');
            }
        }
        if offset != 0.0 {
            for l in lines.iter_mut() {
                l.time = (l.time - offset).max(0.0);
            }
        }
        lines.sort_by(|a, b| {
            a.time
                .partial_cmp(&b.time)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Self {
            timed: any_timed,
            lines,
            plain: plain.trim_end().to_string(),
        }
    }

    /// Index of the line that should be highlighted for `position` seconds.
    pub fn current_index(&self, position: f64) -> Option<usize> {
        if !self.timed || self.lines.is_empty() {
            return None;
        }
        let mut idx = None;
        for (i, line) in self.lines.iter().enumerate() {
            if line.time <= position + 0.05 {
                idx = Some(i);
            } else {
                break;
            }
        }
        idx
    }
}

fn parse_time(tag: &str) -> Option<f64> {
    // mm:ss.xx or mm:ss:xx or m:ss.xx
    let tag = tag.trim();
    if tag.contains(':') {
        let parts: Vec<&str> = tag.split(':').collect();
        if parts.len() == 2 {
            let mins: f64 = f64::from_str(parts[0]).ok()?;
            let secs: f64 = f64::from_str(parts[1]).ok()?;
            return Some(mins * 60.0 + secs);
        }
        if parts.len() == 3 {
            let mins: f64 = f64::from_str(parts[0]).ok()?;
            let secs: f64 = f64::from_str(parts[1]).ok()?;
            let frac: f64 = f64::from_str(parts[2]).ok()?;
            return Some(mins * 60.0 + secs + frac / 100.0);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_tempos_e_a_tag_offset() {
        let p = ParsedLyrics::parse("[ar:x]\n[offset:+500]\n[00:10.00]a\n[00:20.50]b\n[00:30.00][00:40.00]c");
        assert!(p.timed);
        assert_eq!(p.lines.len(), 4);
        assert!((p.lines[0].time - 9.5).abs() < 1e-9);
        assert_eq!(p.current_index(25.0), Some(1));
        assert_eq!(p.current_index(5.0), None);
    }
}
