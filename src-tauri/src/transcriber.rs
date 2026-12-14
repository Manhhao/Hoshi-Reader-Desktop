use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::AppHandle;
use tauri::ipc::Channel;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::sasayaki::{self, SasayakiToken};
use crate::{aligner, library};

#[cfg(target_os = "macos")]
#[path = "transcriber/macos.rs"]
mod backend;
#[cfg(windows)]
#[path = "transcriber/nakuru.rs"]
mod backend;

mod sounds;
mod transcript;

use crate::sync::storage::SASAYAKI_TRANSCRIPT as TRANSCRIPT_FILE;
use transcript::{Part, Transcript};

#[derive(Serialize)]
pub struct TranscriptProgress {
    through: f64,
    duration: f64,
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Progress {
    Downloading {
        fraction: f64,
    },
    Transcribing {
        through: f64,
        duration: f64,
        remaining: Option<f64>,
    },
    #[cfg(target_os = "macos")]
    Rechecking {
        done: usize,
        total: usize,
        remaining: Option<f64>,
    },
    Aligning,
}

enum Event {
    Download(f64),
    Tokens(Vec<SasayakiToken>, f64),
    Finish(Option<String>),
}

type Events = mpsc::UnboundedSender<Event>;

static RUNNING: Mutex<Option<CancellationToken>> = Mutex::new(None);

struct Job;

impl Drop for Job {
    fn drop(&mut self) {
        if let Some(cancel) = RUNNING.lock().unwrap().take() {
            cancel.cancel();
        }
    }
}

#[tauri::command]
pub async fn sasayaki_transcriber_status(app: AppHandle) -> &'static str {
    backend::status(app).await
}

#[tauri::command(async)]
pub fn sasayaki_load_transcript(app: AppHandle, id: String) -> Option<TranscriptProgress> {
    let saved = Transcript::load(&library::book_dir(&app, &id)?.join(TRANSCRIPT_FILE))?;
    Some(TranscriptProgress {
        through: saved.through,
        duration: saved.duration,
    })
}

#[tauri::command]
pub fn sasayaki_clear_transcript(app: AppHandle, id: String) -> Result<(), String> {
    let root = library::book_dir(&app, &id).ok_or_else(|| format!("Book {id} was not found"))?;
    library::delete(&root.join(TRANSCRIPT_FILE))
}

#[tauri::command]
pub fn sasayaki_pause_transcription() {
    if let Some(cancel) = RUNNING.lock().unwrap().as_ref() {
        cancel.cancel();
    }
}

#[tauri::command]
pub async fn sasayaki_transcribe(
    app: AppHandle,
    id: String,
    path: String,
    performance: i32,
    on_progress: Channel<Progress>,
) -> Result<(), String> {
    let cancel = CancellationToken::new();
    {
        let mut running = RUNNING.lock().unwrap();
        if running.is_some() {
            return Ok(());
        }
        *running = Some(cancel.clone());
    }
    let _job = Job;
    let root = library::book_dir(&app, &id).ok_or_else(|| format!("Book {id} was not found"))?;
    let progress = |progress: Progress| on_progress.send(progress).ok();
    let audio = backend::prepare(&path)?;
    let duration = audio.duration;

    let mut playback = sasayaki::load_sasayaki_playback(&root).unwrap_or_default();
    playback.audio_path = Some(path.clone());
    sasayaki::save_sasayaki_playback(&playback, &root).ok();

    let transcript_path = root.join(TRANSCRIPT_FILE);
    let mut transcript = Transcript::open(&transcript_path, duration)?;

    progress(Progress::Transcribing {
        through: transcript.through,
        duration,
        remaining: None,
    });
    if !transcript.is_complete() {
        let (sender, mut events) = mpsc::unbounded_channel();
        #[cfg(target_os = "macos")]
        let audio = audio.clone();
        backend::start(
            &app,
            audio,
            transcript.through,
            performance,
            sender,
            cancel.clone(),
        )?;
        let mut unsaved = Vec::new();
        let mut through = transcript.through;

        let start = transcript.through;
        let mut first_result = None;
        let mut last_persist = Instant::now();
        let mut error = None;
        while let Some(event) = events.recv().await {
            match event {
                Event::Download(fraction) => {
                    progress(Progress::Downloading { fraction });
                }
                Event::Tokens(tokens, end) => {
                    unsaved.extend(tokens);
                    through = end;
                    let elapsed = first_result
                        .get_or_insert_with(Instant::now)
                        .elapsed()
                        .as_secs_f64();
                    let processed = through - start;
                    let remaining = (elapsed > 3.0 && processed > 30.0)
                        .then(|| (duration - through) * elapsed / processed);
                    progress(Progress::Transcribing {
                        through,
                        duration,
                        remaining,
                    });
                    if through > transcript.through
                        && last_persist.elapsed() > Duration::from_secs(15)
                    {
                        last_persist = Instant::now();
                        transcript.append(
                            &transcript_path,
                            Part::new(transcript.through, through, &unsaved, false),
                        )?;
                        unsaved.clear();
                    }
                }
                Event::Finish(result) => error = result,
            }
        }
        if error.is_none() && !cancel.is_cancelled() {
            through = duration;
        }
        if through > transcript.through || !unsaved.is_empty() {
            transcript.append(
                &transcript_path,
                Part::new(transcript.through, through, &unsaved, false),
            )?;
        }
        if let Some(error) = error {
            return Err(error);
        }
    }

    let tokens = transcript.main_tokens();
    if tokens.is_empty() {
        return Ok(());
    }

    progress(Progress::Aligning);
    let book = app.clone();
    let measuring = cancel.clone();
    let (source, transcript, mut tokens, mut result) =
        tauri::async_runtime::spawn_blocking(move || {
            let source = sasayaki::build_source(&book, &id)?;
            if transcript.is_complete()
                && transcript.sounds.is_none()
                && let Some(ranges) = sounds::measure(path.as_ref(), duration, &measuring)
            {
                transcript.save_sounds(&transcript_path, ranges)?;
            }
            let result = aligner::align(
                &source,
                &tokens,
                transcript.sounds.as_deref().unwrap_or_default(),
            );
            Ok::<_, String>((source, transcript, tokens, result))
        })
        .await
        .unwrap()?;

    if transcript.is_complete() {
        #[cfg(target_os = "macos")]
        let transcript = {
            let mut transcript = transcript;
            let gaps = aligner::rechecks(&source, &result.matches);
            let total = gaps.len();
            let unchecked: Vec<_> = gaps
                .into_iter()
                .filter(|(range, _)| {
                    !transcript
                        .rechecks()
                        .any(|p| p.from == range.start && p.to == range.end)
                })
                .collect();
            let started = Instant::now();
            for (index, (range, text)) in unchecked.iter().enumerate() {
                if cancel.is_cancelled() {
                    break;
                }
                let left = unchecked.len() - index;
                progress(Progress::Rechecking {
                    done: total - left,
                    total,
                    remaining: (index > 0)
                        .then(|| started.elapsed().as_secs_f64() / index as f64 * left as f64),
                });
                let heard = recheck(&app, audio.clone(), range, &cancel).await?;
                if cancel.is_cancelled() {
                    break;
                }
                let original: Vec<_> = tokens
                    .iter()
                    .filter(|t| t.start >= range.start && t.end <= range.end)
                    .cloned()
                    .collect();
                let text = &source.text[text.clone()];
                let better =
                    aligner::exact_count(&heard, text) > aligner::exact_count(&original, text);
                let part = Part::new(
                    range.start,
                    range.end,
                    if better { &heard } else { &[] },
                    true,
                );
                transcript.append(&root.join(TRANSCRIPT_FILE), part)?;
            }
            transcript
        };
        progress(Progress::Aligning);
        result = tauri::async_runtime::spawn_blocking(move || {
            let sounds = transcript.sounds.as_deref().unwrap_or_default();
            if transcript.rechecks().next().is_some() {
                transcript.apply_rechecks(&mut tokens);
                result = aligner::align(&source, &tokens, sounds);
            }
            aligner::fill_gaps(&mut result, &source, &tokens, sounds);
            result
        })
        .await
        .unwrap();
    }
    let folder = library::load_metadata_at(&root).unwrap().folder;
    crate::sync::storage::shared()
        .save_sasayaki_match(&result, &folder, &root)
        .map_err(|error| error.to_string())
}

#[cfg(target_os = "macos")]
async fn recheck(
    app: &AppHandle,
    mut audio: backend::Audio,
    range: &std::ops::Range<f64>,
    cancel: &CancellationToken,
) -> Result<Vec<SasayakiToken>, String> {
    let (sender, mut events) = mpsc::unbounded_channel();
    let job = cancel.child_token();
    audio.end = range.end + 3.0;
    backend::start(
        app,
        audio,
        (range.start - 3.0).max(0.0),
        0,
        sender,
        job.clone(),
    )?;
    let _guard = job.drop_guard();
    let mut heard = Vec::new();
    while let Some(event) = events.recv().await {
        match event {
            Event::Tokens(tokens, _) => heard.extend(
                tokens
                    .into_iter()
                    .filter(|t| t.start >= range.start && t.end <= range.end),
            ),
            Event::Finish(Some(error)) if !cancel.is_cancelled() => return Err(error),
            _ => {}
        }
    }
    Ok(heard)
}
