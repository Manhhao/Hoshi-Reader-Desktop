use std::fs::{self, OpenOptions};
use std::io::Write;
use std::ops::Range;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::sasayaki::SasayakiToken;
use crate::sync::storage::write_atomic;

#[derive(Serialize, Deserialize)]
struct Header {
    version: u32,
    duration: f64,
}

#[derive(Serialize, Deserialize)]
pub struct Part {
    pub from: f64,
    pub to: f64,
    text: String,
    times: Vec<i64>,
    recheck: bool,
}

impl Part {
    pub fn new(from: f64, to: f64, tokens: &[SasayakiToken], recheck: bool) -> Self {
        let mut text = String::new();
        let mut times = Vec::new();
        for token in tokens {
            text.push_str(&token.text);
            let pair = [centiseconds(token.start), centiseconds(token.end)];
            for _ in token.text.chars() {
                times.extend(pair);
            }
        }
        Self {
            from,
            to,
            text,
            times,
            recheck,
        }
    }

    fn tokens(&self) -> impl Iterator<Item = SasayakiToken> + '_ {
        self.text
            .chars()
            .zip(self.times.as_chunks::<2>().0)
            .map(|(c, pair)| SasayakiToken {
                text: c.to_string(),
                start: pair[0] as f64 / 100.0,
                end: pair[1] as f64 / 100.0,
            })
    }
}

fn centiseconds(seconds: f64) -> i64 {
    (seconds * 100.0).round() as i64
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sounds {
    sound_starts: Vec<i64>,
    sound_ends: Vec<i64>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Record {
    Part(Part),
    Sounds(Sounds),
}

#[derive(Default)]
pub struct Transcript {
    pub duration: f64,
    pub through: f64,
    parts: Vec<Part>,
    pub sounds: Option<Vec<Range<f64>>>,
}

impl Transcript {
    pub fn load(path: &Path) -> Option<Self> {
        let data = fs::read(path).ok()?;
        let mut lines = data.split(|&b| b == b'\n').filter(|l| !l.is_empty());
        let header: Header = serde_json::from_slice(lines.next()?).ok()?;
        if header.version != 1 {
            return None;
        }
        let mut transcript = Self {
            duration: header.duration,
            ..Self::default()
        };
        for line in lines {
            match serde_json::from_slice(line) {
                Ok(Record::Part(part)) if part.times.len() == part.text.chars().count() * 2 => {
                    transcript.push(part)
                }
                Ok(Record::Sounds(s)) => {
                    transcript.sounds = Some(
                        s.sound_starts
                            .into_iter()
                            .zip(s.sound_ends)
                            .map(|(start, end)| start as f64 / 100.0..end as f64 / 100.0)
                            .collect(),
                    );
                }
                _ => {}
            }
        }
        Some(transcript)
    }

    pub fn open(path: &Path, duration: f64) -> Result<Self, String> {
        if let Some(saved) = Self::load(path).filter(|s| s.duration == duration) {
            return Ok(saved);
        }
        let data = line(&Header {
            version: 1,
            duration,
        })?;
        write_atomic(path, &data).map_err(|e| e.to_string())?;
        Ok(Self {
            duration,
            ..Self::default()
        })
    }

    fn push(&mut self, part: Part) {
        if !part.recheck {
            self.through = self.through.max(part.to);
        }
        self.parts.push(part);
    }

    pub fn append(&mut self, path: &Path, part: Part) -> Result<(), String> {
        append(path, &part)?;
        self.push(part);
        Ok(())
    }

    pub fn save_sounds(&mut self, path: &Path, ranges: Vec<Range<f64>>) -> Result<(), String> {
        append(
            path,
            &Sounds {
                sound_starts: ranges.iter().map(|r| centiseconds(r.start)).collect(),
                sound_ends: ranges.iter().map(|r| centiseconds(r.end)).collect(),
            },
        )?;
        self.sounds = Some(ranges);
        Ok(())
    }

    pub fn is_complete(&self) -> bool {
        self.duration > 0.0 && self.through + 1.5 >= self.duration
    }

    pub fn main_tokens(&self) -> Vec<SasayakiToken> {
        self.parts
            .iter()
            .filter(|p| !p.recheck)
            .flat_map(Part::tokens)
            .collect()
    }

    pub fn rechecks(&self) -> impl Iterator<Item = &Part> {
        self.parts.iter().filter(|p| p.recheck)
    }

    pub fn apply_rechecks(&self, tokens: &mut Vec<SasayakiToken>) {
        for part in self.rechecks().filter(|p| !p.text.is_empty()) {
            tokens.retain(|t| t.start < part.from || t.end > part.to);
            tokens.extend(part.tokens());
        }
        tokens.sort_by(|a, b| a.start.total_cmp(&b.start));
    }
}

fn line(value: &impl Serialize) -> Result<Vec<u8>, String> {
    let mut data = vec![b'\n'];
    serde_json::to_writer(&mut data, value).map_err(|e| e.to_string())?;
    Ok(data)
}

fn append(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let data = line(value)?;
    OpenOptions::new()
        .append(true)
        .open(path)
        .and_then(|mut file| file.write_all(&data))
        .map_err(|e| e.to_string())
}
