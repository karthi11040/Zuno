//! Lyrics timed to the music, from lrclib.net.
use serde_json::Value;

/// Seconds into the song, and what is sung from then on.
pub type Lines = Vec<(f64, String)>;

/// What to ask for a song.
pub fn url(title: &str, artist: &str) -> String {
    let enc = |s: &str| s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>();
    // Players often give several names; the first is the likeliest to be known.
    // What follows a line break is not part of the name.
    let artist = artist.split([',', ';', '&', '\n']).next().unwrap_or("").trim();
    format!("https://lrclib.net/api/search?track_name={}&artist_name={}", enc(title.trim()), enc(artist))
}

/// Fast single-track lookup URL (~15 KB instead of ~280 KB search response).
pub fn get_url(title: &str, artist: &str, duration: f64) -> String {
    let base = url(title, artist).replace("/api/search?", "/api/get?");
    if duration > 0.0 {
        format!("{base}&duration={}", duration.round() as i64)
    } else {
        base
    }
}

/// The lines of the best answer with timed words: supports both `/api/get` object and `/api/search` array.
pub fn pick(json: &str, duration: f64) -> Lines {
    let Ok(val) = serde_json::from_str::<Value>(json) else { return vec![] };
    match val {
        Value::Object(obj) => obj.get("syncedLyrics").and_then(Value::as_str).map(parse).unwrap_or_default(),
        Value::Array(all) => {
            let try_tol = |tol: Option<f64>| {
                all.iter()
                    .filter(|v| match tol {
                        Some(t) if duration > 0.0 => v["duration"].as_f64().is_none_or(|d| (d - duration).abs() <= t),
                        _ => true,
                    })
                    .filter_map(|v| v["syncedLyrics"].as_str())
                    .map(parse)
                    .find(|l| !l.is_empty())
            };
            try_tol(Some(4.0)).or_else(|| try_tol(Some(10.0))).or_else(|| try_tol(None)).unwrap_or_default()
        }
        _ => vec![],
    }
}

/// Parse `[mm:ss.cc] words` including multi-timestamp lines like `[00:12.00][01:05.00] Chorus`.
fn parse(lrc: &str) -> Lines {
    let mut out: Lines = vec![];
    for raw in lrc.lines() {
        let mut rest = raw.trim();
        let mut stamps = vec![];
        while let Some(after) = rest.strip_prefix('[') {
            let Some((tag, tail)) = after.split_once(']') else { break };
            let Some((m, s)) = tag.split_once(':') else { break };
            let (Ok(min), Ok(sec)) = (m.trim().parse::<u32>(), s.trim().parse::<f64>()) else { break };
            stamps.push(min as f64 * 60.0 + sec);
            rest = tail.trim_start();
        }
        let words = rest.trim();
        for t in stamps {
            out.push((t, words.to_string()));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// What is being sung at this second; nothing before the first words and in pauses.
pub fn at(lines: &[(f64, String)], t: f64) -> Option<&str> {
    lines.iter().rev().find(|l| l.0 <= t).map(|l| l.1.as_str()).filter(|s| !s.is_empty())
}

/// Previous, current, and next non-empty lyric lines around timestamp `t`.
pub fn window(lines: &[(f64, String)], t: f64) -> (Option<&str>, Option<&str>, Option<&str>) {
    let idx = lines.iter().rposition(|l| l.0 <= t);
    match idx {
        Some(i) => {
            let prev = lines[..i].iter().rev().map(|l| l.1.as_str()).find(|s| !s.is_empty());
            let cur = (!lines[i].1.is_empty()).then_some(lines[i].1.as_str());
            let next = lines[i + 1..].iter().map(|l| l.1.as_str()).find(|s| !s.is_empty());
            (prev, cur, next)
        }
        None => (None, None, lines.iter().map(|l| l.1.as_str()).find(|s| !s.is_empty())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn follows_the_song() {
        let json = r#"[{"duration":90,"syncedLyrics":"[00:01.00] wrong length"},{"duration":200.5,"syncedLyrics":"[ar:X]\n[00:12.50] one\n[01:00.00] \n[01:05.00][01:15.00] two"}]"#;
        let l = pick(json, 201.0);
        assert_eq!((at(&l, 1.0), at(&l, 13.0), at(&l, 61.0), at(&l, 70.0), at(&l, 76.0)), (None, Some("one"), None, Some("two"), Some("two")));
        assert_eq!(window(&l, 13.0), (None, Some("one"), Some("two")));
        assert_eq!(window(&l, 70.0), (Some("one"), Some("two"), Some("two")));
        let obj = pick(r#"{"duration":111,"syncedLyrics":"[00:17.96] This song is dedicated to you"}"#, 111.0);
        assert_eq!(at(&obj, 18.0), Some("This song is dedicated to you"));
        assert!(pick("nonsense", 1.0).is_empty());
        assert_eq!(url("A b", "C, D"), "https://lrclib.net/api/search?track_name=A%20b&artist_name=C");
        assert_eq!(get_url("A b", "C, D", 111.2), "https://lrclib.net/api/get?track_name=A%20b&artist_name=C&duration=111");
    }
}
