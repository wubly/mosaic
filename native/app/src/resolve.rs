use mosaic_audio::SourceSpec;
use mosaic_core::model::{Source, Track};
use mosaic_services::soundcloud::client_types::StreamKind;
use mosaic_services::Services;

use crate::player::Stream;

/// Turns a track into something the engine can open. Errors are user-facing messages.
pub async fn resolve_stream(
    services: &Services,
    track: &Track,
    seek_to: f64,
) -> Result<Stream, String> {
    match track.source {
        Source::Local => {
            let path = services
                .local_path(&track.id)
                .ok_or_else(|| "Could not play this track".to_string())?;
            Ok(Stream {
                source: SourceSpec::File(path),
                silence: None,
            })
        }
        Source::SoundCloud => {
            let info = services
                .sc_stream(&track.id)
                .await
                .map_err(|e| e.to_string())?;
            let source = match info.kind {
                StreamKind::Progressive => SourceSpec::Http { url: info.url },
                StreamKind::Hls(_) => SourceSpec::Hls {
                    playlist_url: info.url,
                },
            };
            Ok(Stream {
                source,
                silence: info.silence,
            })
        }
        Source::YouTube => {
            let id = track
                .video_id
                .clone()
                .or_else(|| track.id.key().strip_prefix("yt:").map(str::to_string))
                .ok_or("Could not play this track")?;
            let playback = services.yt_stream(&id).await.map_err(|e| e.to_string())?;
            Ok(Stream {
                source: SourceSpec::Http { url: playback.url },
                silence: None,
            })
        }
        Source::Monochrome => Ok(Stream {
            source: SourceSpec::Http {
                url: mosaic_services::monochrome::stream_url(&track.id),
            },
            silence: None,
        }),
        #[cfg(feature = "spotify")]
        Source::Spotify => spotify(services, track, seek_to).await,
        _ => Err("Could not play this track".into()),
    }
}

#[cfg(feature = "spotify")]
async fn spotify(services: &Services, track: &Track, seek_to: f64) -> Result<Stream, String> {
    use mosaic_services::spotify::playback::begin_load;

    /// How long librespot gets to produce the first audio before the fallback takes over.
    const FIRST_AUDIO: std::time::Duration = std::time::Duration::from_secs(12);
    let superseded = || Err("Another track was started".to_string());

    let ticket = begin_load();
    loop {
        let playback = services
            .spotify_playback()
            .await
            .map_err(|e| e.to_string())?;
        // Starting a player takes a moment: don't play over whatever was picked meanwhile.
        if !ticket.current() {
            return superseded();
        }
        if !playback.has_fallback() {
            return spotify_load(&playback, track, seek_to, None);
        }
        let (tx, started) = tokio::sync::oneshot::channel();
        let failed = match spotify_load(&playback, track, seek_to, Some(tx)) {
            Ok(stream) => match tokio::time::timeout(FIRST_AUDIO, started).await {
                Ok(Ok(Ok(()))) => return Ok(stream),
                Ok(Ok(Err(message))) => message,
                Ok(Err(_)) => "librespot dropped the track".into(),
                Err(_) => "librespot didn't start the track in time".into(),
            },
            Err(message) => message,
        };
        // A newer load took librespot over; this one says nothing about whether it works.
        if !ticket.current() {
            return superseded();
        }
        playback.stop();
        services.spotify_librespot_failed(&failed);
    }
}

/// Told once whether a track started (its first audio arrived) or failed before that.
#[cfg(feature = "spotify")]
type Started = tokio::sync::oneshot::Sender<Result<(), String>>;

/// Loads `track` into `playback`. With `started`, a failure before the first audio goes there
/// instead of to the deck.
#[cfg(feature = "spotify")]
fn spotify_load(
    playback: &mosaic_services::spotify::playback::SpotifyPlayback,
    track: &Track,
    seek_to: f64,
    started: Option<Started>,
) -> Result<Stream, String> {
    use std::sync::{Arc, Mutex};

    use mosaic_services::spotify::playback::Target;

    let uri = track.uri.clone().ok_or("Could not play this track")?;
    let seeker = playback.clone();
    let duration = (track.duration > 0).then(|| track.duration as f64 / 1000.0);
    let (producer, handle) = mosaic_audio::push_pair(seek_to, duration, move |secs| {
        seeker.seek((secs.max(0.0) * 1000.0) as u32);
    });
    let (writer, finisher, failer) = (producer.clone(), producer.clone(), producer);
    let from = uri.clone();
    let started = Arc::new(Mutex::new(started));
    let take = move || started.lock().ok().and_then(|mut s| s.take());
    let (on_write, on_finish, on_fail) = (take.clone(), take.clone(), take);
    let target = Target {
        write: Arc::new(move |samples| {
            if let Some(tx) = on_write() {
                let _ = tx.send(Ok(()));
            }
            writer.write(samples)
        }),
        finish: Arc::new(move || {
            if let Some(tx) = on_finish() {
                let _ = tx.send(Ok(()));
            }
            finisher.finish();
        }),
        fail: Arc::new(move |message| match on_fail() {
            Some(tx) => {
                let _ = tx.send(Err(message));
            }
            None => failer.fail(message),
        }),
        moved: Arc::new(move |to| {
            let _ = crate::external::sender().send(crate::external::External::SpotifyMoved {
                from: from.clone(),
                to,
            });
        }),
    };
    playback
        .load(
            &uri,
            track
                .album_id
                .as_ref()
                .map(|id| format!("spotify:album:{id}"))
                .as_deref(),
            (seek_to.max(0.0) * 1000.0) as u32,
            target,
        )
        .map_err(|e| e.to_string())?;
    Ok(Stream {
        source: SourceSpec::Push(handle),
        silence: None,
    })
}
