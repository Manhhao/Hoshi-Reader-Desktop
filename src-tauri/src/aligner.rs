use std::collections::HashSet;
use std::ops::Range;
use unicode_normalization::UnicodeNormalization;

use crate::sasayaki::{
    Chapter, RE_CHARACTER, SasayakiMatch, SasayakiMatchData, SasayakiToken, Source, find_text,
};

const PROBE_LENGTH: usize = 12;
const PROBE_STRIDE: usize = 100;
const MAX_BLOCK: usize = 2000;
const MAX_SECONDS_PER_CHARACTER: f64 = 0.7;
const DURATION_OVERHEAD: f64 = 1.0;
const MAX_EDGE: usize = 12;
const END_PADDING: f64 = 0.3;
const LEADING_GAP: f64 = 0.5;
const CHARACTER_SPAN: f64 = 0.15;
const START_LEAD: f64 = 0.15;
const SOUND_LEAD: f64 = 0.06;
const SOUND_PADDING: f64 = 0.1;
const COMMA_PAUSE: f64 = 0.4;
const EXACT_WINDOW: usize = 20;
const EXACT_SHARE: usize = 4;

#[derive(Clone, Copy)]
struct Timing {
    start: f64,
    end: f64,
    exact: bool,
}

struct Speech {
    characters: Vec<char>,
    timings: Vec<Timing>,
}

impl Speech {
    fn new(tokens: &[SasayakiToken]) -> Self {
        let mut characters = Vec::new();
        let mut timings = Vec::new();
        for token in tokens {
            for found in RE_CHARACTER.find_iter(&token.text) {
                let character = normalize(found.as_str().chars().next().unwrap());
                characters.push(character);
                timings.push(Timing {
                    start: token.start,
                    end: token.end,
                    exact: false,
                });
            }
        }
        Speech {
            characters,
            timings,
        }
    }
}

#[derive(Clone, Copy)]
struct Anchor {
    speech: usize,
    book: usize,
}

struct Span {
    from: f64,
    to: f64,
    lower: usize,
    upper: usize,
}

pub fn align(
    source: &Source,
    tokens: &[SasayakiToken],
    sounds: &[Range<f64>],
) -> SasayakiMatchData {
    let book: Vec<char> = source
        .text
        .iter()
        .map(|&character| normalize(character))
        .collect();
    let speech = Speech::new(tokens);
    let mut times = vec![None; book.len()];
    let anchors = anchors(&speech, &book, &source.chapters);
    for pair in anchors.windows(2) {
        let (anchor, next) = (pair[0], pair[1]);
        if next.speech <= anchor.speech || next.book <= anchor.book {
            continue;
        }

        let bounded = Anchor {
            speech: next.speech.min(anchor.speech + MAX_BLOCK),
            book: next.book.min(anchor.book + MAX_BLOCK),
        };
        assign(&speech, &book, anchor, bounded, &mut times);
        let tail = Anchor {
            speech: next.speech.saturating_sub(MAX_BLOCK).max(anchor.speech),
            book: next.book.saturating_sub(MAX_BLOCK).max(anchor.book),
        };
        if next.book < book.len() && (tail.speech > anchor.speech || tail.book > anchor.book) {
            assign(&speech, &book, tail, next, &mut times);
        }
    }

    cut(source, &times, sounds)
}

fn normalize(character: char) -> char {
    let mapped = std::iter::once(character)
        .nfkc()
        .collect::<String>()
        .to_lowercase();
    let scalar = mapped.chars().next().unwrap();
    if ('\u{30A1}'..='\u{30F6}').contains(&scalar) {
        return char::from_u32(scalar as u32 - 0x60).unwrap();
    }
    scalar
}

fn anchors(speech: &Speech, book: &[char], chapters: &[Chapter]) -> Vec<Anchor> {
    let mut anchors = vec![Anchor { speech: 0, book: 0 }];
    if let Some(chapter) = chapters
        .iter()
        .find(|chapter| chapter.length >= PROBE_LENGTH)
    {
        let probe = &book[chapter.start..chapter.start + PROBE_LENGTH];
        if find_text(book, probe, chapter.start + 1, book.len()).is_none()
            && let Some(found) = find_text(&speech.characters, probe, 0, speech.characters.len())
        {
            anchors[0] = Anchor {
                speech: found,
                book: chapter.start,
            };
        }
    }

    let mut cursor = 0;
    let mut hit = 0;
    if let Some(last) = speech.characters.len().checked_sub(PROBE_LENGTH) {
        for index in (0..=last).step_by(PROBE_STRIDE) {
            let probe = &speech.characters[index..index + PROBE_LENGTH];
            let limit = if cursor == 0 {
                book.len()
            } else {
                book.len()
                    .min(cursor + MAX_BLOCK + PROBE_LENGTH + index - hit)
            };
            let Some(found) = find_text(book, probe, cursor, limit) else {
                continue;
            };
            if find_text(book, probe, found + 1, limit).is_some() {
                continue;
            }

            cursor = found + PROBE_LENGTH;
            hit = index;
            let previous = anchors.last().unwrap();
            if index > previous.speech && found > previous.book {
                anchors.push(Anchor {
                    speech: index,
                    book: found,
                });
            }
        }
    }
    for chapter in chapters
        .iter()
        .filter(|chapter| chapter.length >= PROBE_LENGTH)
    {
        let probe = &book[chapter.start..chapter.start + PROBE_LENGTH];
        let after = anchors
            .iter()
            .position(|anchor| anchor.book > chapter.start)
            .unwrap_or(anchors.len());
        if anchors[after - 1].book == chapter.start {
            continue;
        }
        let low = anchors[after - 1].speech + 1;
        let high = anchors
            .get(after)
            .map_or(speech.characters.len(), |anchor| anchor.speech);
        let Some(found) = find_text(&speech.characters, probe, low, high) else {
            continue;
        };
        if find_text(&speech.characters, probe, found + 1, high).is_some() {
            continue;
        }
        anchors.insert(
            after,
            Anchor {
                speech: found,
                book: chapter.start,
            },
        );
    }
    anchors.push(Anchor {
        speech: speech.characters.len(),
        book: book.len(),
    });
    anchors
}

fn assign(
    speech: &Speech,
    book: &[char],
    anchor: Anchor,
    next: Anchor,
    times: &mut [Option<Timing>],
) {
    let spoken = &speech.characters[anchor.speech..next.speech];
    let written = &book[anchor.book..next.book];
    let (removed, inserted) = difference(spoken, written);

    let mut offset = 0;
    for (index, &removed) in removed.iter().enumerate() {
        if !removed {
            while offset < inserted.len() && inserted[offset] {
                offset += 1;
            }
        }

        let target = anchor.book + offset.min(written.len() - 1);
        if times[target].is_none() {
            times[target] = Some(Timing {
                exact: !removed,
                ..speech.timings[anchor.speech + index]
            });
        }

        let substitution = offset < inserted.len() && inserted[offset];
        if !removed || substitution {
            offset += 1;
        }
    }
}

fn difference(old: &[char], new: &[char]) -> (Vec<bool>, Vec<bool>) {
    let slot = |diagonal: isize| {
        if diagonal <= 0 {
            -diagonal as usize
        } else {
            diagonal as usize - 1
        }
    };
    let mut trace = Vec::new();
    let mut frontier = vec![0; 2];
    'search: for distance in 0..=old.len() + new.len() {
        trace.push(frontier);
        frontier = vec![0; distance + 1];
        let previous = trace.last().unwrap();
        let depth = distance as isize;
        for diagonal in (-depth..=depth).step_by(2) {
            let mut x = if diagonal == -depth
                || (diagonal != depth
                    && previous[slot(diagonal - 1)] < previous[slot(diagonal + 1)])
            {
                previous[slot(diagonal + 1)]
            } else {
                previous[slot(diagonal - 1)] + 1
            };
            let mut y = (x as isize - diagonal) as usize;
            while x < old.len() && y < new.len() && old[x] == new[y] {
                x += 1;
                y += 1;
            }
            frontier[slot(diagonal)] = x;
            if x >= old.len() && y >= new.len() {
                break 'search;
            }
        }
    }

    let mut removed = vec![false; old.len()];
    let mut inserted = vec![false; new.len()];
    let (mut x, mut y) = (old.len(), new.len());
    for distance in (1..trace.len()).rev() {
        let previous = &trace[distance];
        let diagonal = x as isize - y as isize;
        let depth = distance as isize;
        let preceding = if diagonal == -depth
            || (diagonal != depth && previous[slot(diagonal - 1)] < previous[slot(diagonal + 1)])
        {
            diagonal + 1
        } else {
            diagonal - 1
        };
        let from_x = previous[slot(preceding)];
        let from_y = (from_x as isize - preceding) as usize;
        while x > from_x && y > from_y {
            x -= 1;
            y -= 1;
        }
        if y != from_y {
            inserted[from_y] = true;
        } else {
            removed[from_x] = true;
        }
        (x, y) = (from_x, from_y);
    }
    (removed, inserted)
}

fn cut(source: &Source, times: &[Option<Timing>], sounds: &[Range<f64>]) -> SasayakiMatchData {
    let mut comma_cuts = HashSet::new();
    let mut matches: Vec<SasayakiMatch> = Vec::new();
    let mut unmatched = 0;
    for chapter in &source.chapters {
        let mut start = chapter.start;
        for index in chapter.start..chapter.end() {
            if !is_boundary(source, chapter, start, index) {
                continue;
            }

            if let Some(span) = time(start, index, chapter, times, sounds, matches.last()) {
                if !source.sentence_ends[index] && index + 1 != chapter.end() {
                    comma_cuts.insert((chapter.chapter_index, span.lower - chapter.start));
                }
                matches.push(SasayakiMatch {
                    id: format!("{}-{}", chapter.chapter_index, span.lower - chapter.start),
                    start_time: span.from,
                    end_time: span.to,
                    text: source.text[span.lower..=span.upper].iter().collect(),
                    chapter_index: chapter.chapter_index,
                    start: span.lower - chapter.start,
                    length: span.upper - span.lower + 1,
                    times: Some(
                        times[span.lower..=span.upper]
                            .iter()
                            .map(|t| t.map(|t| ((t.start - span.from) * 100.0).round() as i64))
                            .collect(),
                    ),
                });
            } else {
                unmatched += 1;
            }
            start = index + 1;
        }
    }

    matches.sort_by(|a, b| a.start_time.total_cmp(&b.start_time));
    for index in 0..matches.len() {
        let cue = &matches[index];
        let next = matches.get(index + 1);
        let limit = next.map_or(f64::INFINITY, |next| next.start_time);
        let continues = next.is_some_and(|next| {
            next.chapter_index == cue.chapter_index && next.start == cue.start + cue.length
        });
        let sound = last_sound(cue, sounds);
        let short_pause = sound.is_some_and(|i| {
            sounds
                .get(i + 1)
                .is_some_and(|next| next.start - sounds[i].end < COMMA_PAUSE)
        });
        matches[index].end_time =
            if continues && comma_cuts.contains(&(cue.chapter_index, cue.start)) && short_pause {
                cue.end_time.max(limit)
            } else if let Some(i) = sound
                && sounds[i].end < limit
            {
                (sounds[i].end + SOUND_PADDING).min(limit)
            } else {
                cue.end_time.max((cue.end_time + END_PADDING).min(limit))
            };
    }

    SasayakiMatchData {
        matches,
        unmatched,
        images: source.images.clone(),
    }
}

fn last_sound(cue: &SasayakiMatch, sounds: &[Range<f64>]) -> Option<usize> {
    let last = cue.times.as_ref()?.iter().flatten().next_back()?;
    let start = cue.start_time + *last as f64 / 100.0;
    let index = sounds
        .partition_point(|s| s.start <= start)
        .checked_sub(1)?;
    (sounds[index].end >= start).then_some(index)
}

fn is_boundary(source: &Source, chapter: &Chapter, start: usize, index: usize) -> bool {
    if source.sentence_ends[index] || index == chapter.end() - 1 {
        return true;
    }

    source.segment_ends[index]
        && index > start
        && index + 2 < chapter.end()
        && !source.sentence_ends[index + 1]
}

fn time(
    start: usize,
    index: usize,
    chapter: &Chapter,
    times: &[Option<Timing>],
    sounds: &[Range<f64>],
    previous: Option<&SasayakiMatch>,
) -> Option<Span> {
    let low = start.saturating_sub(EXACT_WINDOW).max(chapter.start);
    let high = (index + EXACT_WINDOW).min(chapter.end() - 1);
    let exact = (low..=high)
        .filter(|&i| times[i].is_some_and(|timing| timing.exact))
        .count();
    if exact * EXACT_SHARE < high - low + 1 {
        return None;
    }
    let timed: Vec<usize> = (start..=index).filter(|&i| times[i].is_some()).collect();
    let (Some(&first), Some(&last)) = (timed.first(), timed.last()) else {
        return None;
    };

    let first_timing = times[first].unwrap();
    let to = times[last].unwrap().end;
    let lower = if first - start <= MAX_EDGE {
        start
    } else {
        first
    };
    let upper = if index - last <= MAX_EDGE {
        index
    } else {
        last
    };
    let mut from = first_timing.start;
    if timed.len() >= 2 && times[timed[1]].unwrap().start - first_timing.end > LEADING_GAP {
        from = times[timed[1]].unwrap().start;
    } else {
        from = from.max(first_timing.end - CHARACTER_SPAN);
    }
    let continues = previous.is_some_and(|p| {
        p.chapter_index == chapter.chapter_index && chapter.start + p.start + p.length == lower
    });
    let earliest =
        previous
            .map_or(0.0, |p| p.end_time)
            .max(if continues { 0.0 } else { first_timing.start });
    let before = sounds.partition_point(|s| s.start <= first_timing.end);
    if before > 0 && sounds[before - 1].start >= earliest {
        from = sounds[before - 1].start - SOUND_LEAD;
    } else {
        from -= START_LEAD;
    }

    if !within_budget(from, to, upper - lower + 1) {
        return trim(start, index, &timed, times);
    }

    Some(Span {
        from,
        to,
        lower,
        upper,
    })
}

fn trim(start: usize, index: usize, timed: &[usize], times: &[Option<Timing>]) -> Option<Span> {
    let at = |position: usize| times[timed[position]].unwrap();
    let (mut first, mut last) = (0, timed.len() - 1);
    while first < last && at(first + 1).start - at(first).end > LEADING_GAP {
        first += 1;
    }
    while last > first && at(last).start - at(last - 1).end > LEADING_GAP {
        last -= 1;
    }

    let lower = if timed[first] - start <= MAX_EDGE {
        start
    } else {
        timed[first]
    };
    let upper = if index - timed[last] <= MAX_EDGE {
        index
    } else {
        timed[last]
    };
    let from = at(first).start.max(at(first).end - CHARACTER_SPAN) - START_LEAD;
    let to = at(last).end;
    within_budget(from, to, upper - lower + 1).then_some(Span {
        from,
        to,
        lower,
        upper,
    })
}

fn within_budget(from: f64, to: f64, span: usize) -> bool {
    to > from && (to - from) <= DURATION_OVERHEAD + MAX_SECONDS_PER_CHARACTER * span as f64
}

struct Gap<'a> {
    chapter: &'a Chapter,
    previous: &'a SasayakiMatch,
    next: &'a SasayakiMatch,
    #[cfg(target_os = "macos")]
    after: Option<&'a SasayakiMatch>,
}

fn gaps<'a>(source: &'a Source, matches: &'a [SasayakiMatch]) -> Vec<Gap<'a>> {
    let mut gaps = Vec::new();
    let mut ordered: Vec<_> = matches.iter().collect();
    ordered.sort_by_key(|m| (m.chapter_index, m.start));
    for group in ordered.chunk_by(|a, b| a.chapter_index == b.chapter_index) {
        let chapter = source
            .chapters
            .iter()
            .find(|c| c.chapter_index == group[0].chapter_index)
            .unwrap();
        for (i, &previous) in group.iter().enumerate().take(group.len() - 1) {
            let next = group[i + 1];
            if previous.start + previous.length < next.start {
                gaps.push(Gap {
                    chapter,
                    previous,
                    next,
                    #[cfg(target_os = "macos")]
                    after: group.get(i + 2).copied(),
                });
            }
        }
    }
    gaps.sort_by(|a, b| a.previous.start_time.total_cmp(&b.previous.start_time));
    gaps
}

#[cfg(target_os = "macos")]
pub fn rechecks(source: &Source, matches: &[SasayakiMatch]) -> Vec<(Range<f64>, Range<usize>)> {
    gaps(source, matches)
        .into_iter()
        .filter_map(|gap| {
            let from = gap.previous.start_time;
            let to = gap.after.map_or(gap.next.end_time, |m| m.start_time);
            let end = gap
                .after
                .map_or(gap.next.start + gap.next.length, |m| m.start);
            let base = gap.chapter.start;
            (to > from).then_some((from..to, base + gap.previous.start..base + end))
        })
        .collect()
}

#[cfg(target_os = "macos")]
pub fn exact_count(tokens: &[SasayakiToken], text: &[char]) -> usize {
    let speech = Speech::new(tokens);
    let mut counts = vec![0; speech.characters.len() + 1];
    for c in text.iter().copied().map(normalize) {
        let mut diagonal = 0;
        for (i, &spoken) in speech.characters.iter().enumerate() {
            let old = counts[i + 1];
            counts[i + 1] = if c == spoken {
                diagonal + 1
            } else {
                old.max(counts[i])
            };
            diagonal = old;
        }
    }
    *counts.last().unwrap()
}

pub fn fill_gaps(
    data: &mut SasayakiMatchData,
    source: &Source,
    tokens: &[SasayakiToken],
    sounds: &[Range<f64>],
) {
    if sounds.is_empty() {
        return;
    }
    let heard: Vec<_> = tokens
        .iter()
        .filter(|t| RE_CHARACTER.is_match(&t.text))
        .collect();
    let mut filled = Vec::new();
    for gap in gaps(source, &data.matches) {
        let next = gap.next;
        let index = sounds.partition_point(|s| s.start <= gap.previous.end_time);
        let limit = sounds.partition_point(|s| s.start < next.start_time);
        if index >= limit {
            continue;
        }
        let first = sounds[index].start;
        if heard
            .iter()
            .any(|t| t.end > first && t.start < next.start_time)
        {
            continue;
        }
        let start = gap.previous.start + gap.previous.length;
        let length = next.start - start;
        let offset = gap.chapter.start + start;
        filled.push(SasayakiMatch {
            id: format!("{}-{start}", next.chapter_index),
            start_time: first - SOUND_LEAD,
            end_time: sounds[limit - 1].end.min(next.start_time),
            text: source.text[offset..offset + length].iter().collect(),
            chapter_index: next.chapter_index,
            start,
            length,
            times: Some(vec![None; length]),
        });
    }
    data.matches.extend(filled);
    data.matches
        .sort_by(|a, b| a.start_time.total_cmp(&b.start_time));
}
