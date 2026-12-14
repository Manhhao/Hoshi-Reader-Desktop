use std::ops::Range;
use std::path::Path;
use tokio_util::sync::CancellationToken;

pub fn measure(path: &Path, duration: f64, cancel: &CancellationToken) -> Option<Vec<Range<f64>>> {
    let mime = crate::sasayaki::audio_mime(path);
    let mut levels = Vec::new();
    let count = (duration * 100.0) as usize;
    while levels.len() < count {
        let start = levels.len() as f64 / 100.0;
        if cancel.is_cancelled() {
            return None;
        }
        let end = (start + 60.0_f64).min(duration);
        let (samples, rate, channels) = crate::pcm::decode(path, start, end, mime)?;
        if rate < 100 || channels == 0 || samples.is_empty() {
            return None;
        }
        let frames = samples.len() / channels;
        let windows = (frames * 100 / rate as usize).min(count - levels.len());
        if windows == 0 {
            break;
        }
        let rate = rate as usize;
        for i in 0..windows {
            let from = i * rate / 100;
            let to = (i + 1) * rate / 100;
            let power = samples[from * channels..to * channels]
                .iter()
                .step_by(channels)
                .map(|&s| (s as f32 / 32768.0).powi(2))
                .sum::<f32>()
                / (to - from) as f32;
            levels.push(10.0 * (power + 1e-12).log10());
        }
    }
    Some(ranges(&levels))
}

fn ranges(levels: &[f32]) -> Vec<Range<f64>> {
    let quiet = threshold(levels.iter().map(|&x| x as f64), -125.0, 0.0, 1.0);
    let mut stretches = Vec::new();
    let mut start = None;
    for (i, &level) in levels.iter().enumerate() {
        if (level as f64) < quiet {
            start.get_or_insert(i);
        } else if let Some(from) = start.take() {
            stretches.push(from..i);
        }
    }
    if let Some(from) = start {
        stretches.push(from..levels.len());
    }
    let minimum = threshold(
        stretches.iter().map(|s| (s.len() as f64).ln()),
        0.0,
        1000_f64.ln(),
        0.05,
    )
    .exp()
    .round() as usize;
    let mut pauses = stretches
        .into_iter()
        .filter(|s| s.len() >= minimum)
        .peekable();
    let mut sounds = Vec::new();
    while let Some(pause) = pauses.next() {
        let end = pauses.peek().map_or(levels.len(), |next| next.start);
        if pause.end < end {
            sounds.push(pause.end as f64 / 100.0..end as f64 / 100.0);
        }
    }
    sounds
}

fn threshold(values: impl Iterator<Item = f64>, low: f64, high: f64, step: f64) -> f64 {
    let last = ((high - low) / step) as usize;
    let mut histogram = vec![0.0; last + 1];
    for value in values {
        histogram[(((value - low) / step) as usize).min(last)] += 1.0;
    }
    let total: f64 = histogram.iter().sum();
    let sum: f64 = histogram
        .iter()
        .enumerate()
        .map(|(i, h)| i as f64 * h)
        .sum();
    let (mut best, mut variance) = (0, -1.0);
    let (mut weight, mut weighted) = (0.0, 0.0);
    for (i, height) in histogram.into_iter().enumerate() {
        weight += height;
        weighted += i as f64 * height;
        if weight > 0.0 && weight < total {
            let delta = weighted / weight - (sum - weighted) / (total - weight);
            let score = weight * (total - weight) * delta * delta;
            if score > variance {
                best = i;
                variance = score;
            }
        }
    }
    low + (best as f64 + 0.5) * step
}
