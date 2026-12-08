//! Spotify's own song radio for a track, so a Spotify track played on its own carries on the
//! way it does in Spotify's apps.
//!
//! Spotify keeps song radio to its own apps: its radio service refuses the token of Mosaic's
//! Spotify app (`403 RBAC: access denied`), and the Web API can't start a station. So Mosaic
//! borrows the token Spotify's web player uses: `mosaic --spotify-web-token` opens
//! open.spotify.com in a hidden web view with its own profile, reports the token the page sends,
//! and exits. The radio's playlist then plays on Mosaic's own Spotify player as an ordinary
//! context, and Spotify leads the queue from there.

use std::collections::HashMap;
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

use crate::Services;

/// Web player tokens last an hour; renew a little before.
const TOKEN_LIFE: Duration = Duration::from_secs(50 * 60);
/// The hidden web view needs a few seconds to load the web player.
const HIDDEN_TIMEOUT: Duration = Duration::from_secs(45);
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(10 * 60);
const SPCLIENT: &str = "https://spclient.wg.spotify.com";

#[derive(Clone, Debug)]
pub(crate) struct WebToken {
    authorization: String,
    client_token: Option<String>,
    signed_in: bool,
    at: Instant,
}

#[derive(Default)]
pub struct State {
    token: Mutex<Option<WebToken>>,
    /// One web view at a time: callers wait for the token it brings.
    fetching: tokio::sync::Mutex<()>,
    /// Radio playlist per track URI, for this run.
    radios: Mutex<HashMap<String, String>>,
}

/// The radio's playlist in an `inspiredby-mix` answer.
pub(crate) fn radio_playlist(v: &Value) -> Option<String> {
    v["mediaItems"]
        .as_array()?
        .iter()
        .filter_map(|m| m["uri"].as_str())
        .find(|u| u.starts_with("spotify:playlist:"))
        .map(str::to_string)
}

/// A `token` line from the web view, if it is one.
pub(crate) fn token_from(line: &Value) -> Option<WebToken> {
    if line["event"] != "token" {
        return None;
    }
    let authorization = line["authorization"].as_str()?;
    if !authorization.starts_with("Bearer ") {
        return None;
    }
    Some(WebToken {
        authorization: authorization.to_string(),
        client_token: line["client_token"].as_str().map(str::to_string),
        signed_in: line["signed_in"].as_bool().unwrap_or(false),
        at: Instant::now(),
    })
}

impl Services {
    /// Runs Spotify's web player window: hidden for a token, or visible to sign in. `None` when
    /// the sign-in window was closed.
    async fn spotify_web_window(&self, visible: bool) -> Result<Option<WebToken>> {
        let data_dir = self.inner.dirs.images().with_file_name("spotify-open");
        std::fs::create_dir_all(&data_dir)?;
        let exe = std::env::current_exe()?;
        let mut child = Command::new(exe)
            .arg("--spotify-web-token")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| anyhow!("Could not open Spotify's web player: {e}"))?;
        let mut stdin = child.stdin.take().context("no stdin")?;
        let config = json!({ "data_dir": data_dir.to_string_lossy(), "visible": visible });
        stdin.write_all(format!("{config}\n").as_bytes()).await?;
        stdin.flush().await?;
        let stdout = child.stdout.take().context("no stdout")?;
        let limit = if visible {
            SIGN_IN_TIMEOUT
        } else {
            HIDDEN_TIMEOUT
        };
        let result = tokio::time::timeout(limit, async {
            let mut lines = BufReader::new(stdout).lines();
            while let Some(line) = lines.next_line().await? {
                let Ok(v) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                if let Some(token) = token_from(&v) {
                    return Ok(Some(token));
                }
                match v["event"].as_str() {
                    Some("cancelled") => return Ok(None),
                    Some("error") => bail!(
                        "{}",
                        v["message"]
                            .as_str()
                            .unwrap_or("Spotify's web player failed")
                    ),
                    _ => {}
                }
            }
            bail!("Spotify's web player closed unexpectedly")
        })
        .await
        .map_err(|_| anyhow!("Spotify's web player timed out"))?;
        drop(stdin);
        let _ = child.start_kill();
        let token = result?;
        if let Some(t) = &token {
            if let Ok(mut slot) = self.inner.spotify_radio.token.lock() {
                *slot = Some(t.clone());
            }
        }
        Ok(token)
    }

    /// Opens Spotify's sign-in page in a window, for song radio as the user's own account.
    /// True once signed in, false if the window was closed.
    pub async fn spotify_web_sign_in(&self) -> Result<bool> {
        let _one = self.inner.spotify_radio.fetching.lock().await;
        Ok(self
            .spotify_web_window(true)
            .await?
            .is_some_and(|t| t.signed_in))
    }

    /// A web player token, from the last one while it's fresh.
    async fn spotify_web_token(&self, renew: bool) -> Result<WebToken> {
        let cached = || {
            self.inner
                .spotify_radio
                .token
                .lock()
                .ok()
                .and_then(|t| t.clone())
                .filter(|t| t.at.elapsed() < TOKEN_LIFE)
        };
        if !renew {
            if let Some(t) = cached() {
                return Ok(t);
            }
        }
        let started = Instant::now();
        let _one = self.inner.spotify_radio.fetching.lock().await;
        // Someone else may have fetched one while this waited.
        if let Some(t) = cached().filter(|t| t.at >= started || !renew) {
            return Ok(t);
        }
        self.spotify_web_window(false)
            .await?
            .context("Spotify's web player sent no token")
    }

    /// Fetches a web player token in the background, so the first song radio needn't wait for
    /// the web player to load.
    pub fn spotify_web_warm(&self) {
        let me = self.clone();
        tokio::spawn(async move {
            if let Err(e) = me.spotify_web_token(false).await {
                tracing::info!("spotify radio: no web player token: {e}");
            }
        });
    }

    /// The playlist of Spotify's song radio for `track_uri` (`spotify:track:…`).
    pub async fn spotify_song_radio(&self, track_uri: &str) -> Result<String> {
        if let Some(found) = self
            .inner
            .spotify_radio
            .radios
            .lock()
            .ok()
            .and_then(|r| r.get(track_uri).cloned())
        {
            return Ok(found);
        }
        let url = format!("{SPCLIENT}/inspiredby-mix/v2/seed_to_playlist/{track_uri}");
        for attempt in 0..2 {
            let token = self.spotify_web_token(attempt > 0).await?;
            let mut req = self
                .http()
                .get(&url)
                .query(&[("response-format", "json")])
                .header("Authorization", &token.authorization)
                .header("App-Platform", "WebPlayer")
                .header("Accept", "application/json")
                .timeout(Duration::from_secs(10));
            if let Some(ct) = &token.client_token {
                req = req.header("client-token", ct);
            }
            let res = req.send().await?;
            let status = res.status().as_u16();
            if status == 401 && attempt == 0 {
                continue;
            }
            let body: Value = res.json().await.unwrap_or(Value::Null);
            if !(200..300).contains(&status) {
                bail!("Spotify's song radio said {status}");
            }
            let list = radio_playlist(&body).context("Spotify has no song radio for this")?;
            if let Ok(mut r) = self.inner.spotify_radio.radios.lock() {
                r.insert(track_uri.to_string(), list.clone());
            }
            return Ok(list);
        }
        bail!("Spotify's song radio refused the web player's token")
    }

    /// Whether the last web player token was for a signed-in account.
    pub fn spotify_web_signed_in(&self) -> bool {
        self.inner
            .spotify_radio
            .token
            .lock()
            .ok()
            .and_then(|t| t.as_ref().map(|t| t.signed_in))
            .unwrap_or(false)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/spotify/radio.rs"]
mod tests;
