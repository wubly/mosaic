//! Spotify Connect: pick the device Spotify plays on, and control another device (a phone with
//! earbuds, a speaker, the Spotify app) from Mosaic's player bar.
//!
//! While a remote device is picked, the player bar shows what that device plays and its
//! buttons, keys and media keys drive it through the Web API; Mosaic's own deck stays paused.
//! Playing a Spotify track or list in Mosaic sends it to the device; playing anything else
//! comes back to this computer. When nothing plays here and another device starts playing,
//! Mosaic follows it on its own, the way Spotify's apps do.

use std::time::{Duration, Instant};

use iced::widget::{button, column, container, mouse_area, row, stack, text, tooltip, Space};
use iced::{Alignment, Element, Length, Task};
use mosaic_core::format::fmt_secs;
use mosaic_core::model::{Session, Source, Track, TrackId};
use mosaic_services::spotify::connect::{playable_window, Command, Device, Playback, Repeat};

use crate::app::{App, Message};
use crate::player::PlayerInput;
use crate::theme::{styles, Palette};
use crate::widgets::appear;
use crate::widgets::icon::{icon, Icon};
use crate::widgets::wavy_slider::{flat_slider, wavy_slider};

/// How often the controlled device's state is read.
const POLL_REMOTE: Duration = Duration::from_secs(2);
/// How often Mosaic looks for another device starting to play while nothing plays here.
const POLL_IDLE: Duration = Duration::from_secs(5);
/// After a command, polls that may predate it don't overwrite what the bar already shows.
const HOLD: Duration = Duration::from_millis(1500);
/// A command's effect is read back this soon after it lands.
const READ_BACK: Duration = Duration::from_millis(450);
/// Polls in a row that find the device gone before Mosaic stops controlling it.
const GONE_AFTER: u8 = 3;

#[derive(Clone, Debug)]
pub enum Msg {
    TogglePicker,
    ClosePicker,
    /// The device list (without Mosaic's own player) and Mosaic's own device id.
    Devices(Result<(Vec<Device>, Option<String>), String>),
    /// `None` is this computer.
    Pick(Option<Device>),
    Poll,
    Polled(Box<Result<Option<Playback>, String>>, Option<String>),
    Sent(Result<(), String>),
    Seek(f32),
    Volume(f32),
    ToggleShuffle,
    CycleRepeat,
}

#[derive(Default)]
pub struct State {
    pub picker: bool,
    pub devices: Vec<Device>,
    pub loading: bool,
    pub error: String,
    pub remote: Option<Remote>,
    /// A device the user came back from; Mosaic doesn't follow it again on its own while it
    /// keeps playing.
    pub dismissed: Option<String>,
    /// Something played on this computer this session. Until then a paused device is
    /// followed too, so Mosaic opens on what the phone has rather than its own last track.
    pub played_here: bool,
    polling: bool,
}

pub struct Remote {
    pub device: Device,
    pub playback: Playback,
    /// When `playback.progress_ms` was true.
    pub at: Instant,
    /// Polls before this are older than the last command.
    pub hold: Instant,
    gone: u8,
}

impl Remote {
    fn new(device: Device, now: Instant) -> Remote {
        Remote {
            playback: Playback {
                device: Some(device.clone()),
                ..Playback::default()
            },
            device,
            at: now,
            hold: now,
            gone: 0,
        }
    }

    /// Where the device is now, in seconds, counting the time since the last reading.
    pub fn position(&self, now: Instant) -> f64 {
        let mut ms = self.playback.progress_ms as f64;
        if self.playback.playing {
            ms += now.saturating_duration_since(self.at).as_secs_f64() * 1000.0;
        }
        let duration = self.duration();
        let secs = ms / 1000.0;
        if duration > 0.0 {
            secs.min(duration)
        } else {
            secs
        }
    }

    pub fn duration(&self) -> f64 {
        self.playback
            .track
            .as_ref()
            .map_or(0.0, |t| t.duration as f64 / 1000.0)
    }
}

fn err(e: anyhow::Error) -> String {
    e.to_string()
}

/// How a device type reads in the list.
fn kind_label(kind: &str) -> &str {
    match kind {
        "Smartphone" => "Phone",
        "Computer" => "Computer",
        "Speaker" => "Speaker",
        "TV" => "TV",
        "CastAudio" | "CastVideo" => "Cast device",
        "AVR" | "STB" => "Receiver",
        "Tablet" => "Tablet",
        "GameConsole" => "Console",
        "Automobile" => "Car",
        "" => "Device",
        other => other,
    }
}

impl App {
    /// Whether this account can see and control its other Spotify devices.
    pub(crate) fn connect_available(&self) -> bool {
        self.spotify_enabled() && self.services.spotify_can_control()
    }

    pub(crate) fn remote(&self) -> Option<&Remote> {
        self.ui.connect.remote.as_ref()
    }

    /// The track the player bar shows: the controlled device's while one is controlled, else
    /// Mosaic's own. Lyrics, the palette and the lyric position follow this one.
    pub(crate) fn shown_track(&self) -> Option<&Track> {
        match self.remote() {
            Some(r) => r.playback.track.as_ref(),
            None => self.player.track.as_ref(),
        }
    }

    /// After the shown track may have changed from `before`: refreshes the palette and lyrics
    /// when it did.
    pub(crate) fn shown_changed(&mut self, before: Option<TrackId>) -> Task<Message> {
        let after = self.shown_track().map(|t| t.id.clone());
        if before == after {
            return Task::none();
        }
        Task::batch([self.track_changed(), self.fetch_lyrics()])
    }

    /// How often to read Spotify's player state, if at all.
    pub(crate) fn connect_poll_every(&self) -> Option<Duration> {
        if !self.connect_available() || self.ui.hidden {
            return None;
        }
        if self.ui.connect.remote.is_some() {
            Some(POLL_REMOTE)
        } else if !self.player.playing && !self.player.loading {
            Some(POLL_IDLE)
        } else {
            None
        }
    }

    fn fetch_devices(&self) -> Task<Message> {
        let services = self.services.clone();
        Task::perform(
            async move {
                let own = own_device(&services).await;
                services
                    .spotify_devices()
                    .await
                    .map(|list| {
                        let list = list
                            .into_iter()
                            .filter(|d| !d.is_own(own.as_deref()))
                            .collect();
                        (list, own)
                    })
                    .map_err(err)
            },
            |r| Message::Connect(Msg::Devices(r)),
        )
    }

    fn poll_now(&mut self) -> Task<Message> {
        if self.ui.connect.polling {
            return Task::none();
        }
        self.ui.connect.polling = true;
        let services = self.services.clone();
        Task::perform(
            async move {
                let own = own_device(&services).await;
                (services.spotify_player().await.map_err(err), own)
            },
            |(r, own)| Message::Connect(Msg::Polled(Box::new(r), own)),
        )
    }

    fn poll_after(&self, delay: Duration) -> Task<Message> {
        Task::perform(tokio::time::sleep(delay), |()| Message::Connect(Msg::Poll))
    }

    /// Sends `commands` to the controlled device in order, then reads its state back.
    fn send_remote(&mut self, commands: Vec<Command>) -> Task<Message> {
        let Some(r) = self.ui.connect.remote.as_mut() else {
            return Task::none();
        };
        r.hold = Instant::now() + HOLD;
        let device = r.device.id.clone();
        let services = self.services.clone();
        Task::perform(
            async move {
                for c in commands {
                    services.spotify_command(&device, c).await.map_err(err)?;
                }
                Ok(())
            },
            |r| Message::Connect(Msg::Sent(r)),
        )
    }

    /// Starts controlling `device`.
    fn attach(&mut self, device: Device) {
        let now = Instant::now();
        self.ui.connect.dismissed = None;
        self.ui.connect.remote = Some(Remote::new(device, now));
        self.ui.now_playing = false;
    }

    /// Stops controlling the remote device (it keeps playing unless `pause`).
    fn detach(&mut self, pause: bool) -> Task<Message> {
        let Some(r) = self.ui.connect.remote.take() else {
            return Task::none();
        };
        self.ui.connect.dismissed = Some(r.device.id.clone());
        if !(pause && r.playback.playing) {
            return Task::none();
        }
        let services = self.services.clone();
        let device = r.device.id;
        Task::future(async move {
            if let Err(e) = services.spotify_command(&device, Command::Pause).await {
                tracing::warn!("spotify connect: pause failed: {e}");
            }
        })
        .discard()
    }

    pub(crate) fn on_connect(&mut self, msg: Msg) -> Task<Message> {
        let before = self.shown_track().map(|t| t.id.clone());
        let task = self.on_connect_msg(msg);
        Task::batch([task, self.shown_changed(before)])
    }

    fn on_connect_msg(&mut self, msg: Msg) -> Task<Message> {
        match msg {
            Msg::TogglePicker => {
                self.ui.connect.picker = !self.ui.connect.picker;
                if !self.ui.connect.picker {
                    return Task::none();
                }
                self.ui.tune = None;
                self.ui.connect.loading = true;
                self.ui.connect.error.clear();
                Task::batch([self.fetch_devices(), self.poll_now()])
            }
            Msg::ClosePicker => {
                self.ui.connect.picker = false;
                Task::none()
            }
            Msg::Devices(result) => {
                self.ui.connect.loading = false;
                match result {
                    Ok((list, _)) => self.ui.connect.devices = list,
                    Err(e) => self.ui.connect.error = e,
                }
                Task::none()
            }
            Msg::Pick(None) => {
                self.ui.connect.picker = false;
                self.come_back()
            }
            Msg::Pick(Some(device)) => {
                self.ui.connect.picker = false;
                if device.restricted {
                    self.toast(format!("{} can't be controlled right now", device.name));
                    return Task::none();
                }
                if self.remote().is_some_and(|r| r.device.id == device.id) {
                    return Task::none();
                }
                self.hand_over(device)
            }
            Msg::Poll => self.poll_now(),
            Msg::Polled(result, own) => {
                self.ui.connect.polling = false;
                match *result {
                    Ok(state) => self.on_player_state(state, own.as_deref()),
                    Err(e) => {
                        tracing::debug!("spotify connect: no player state: {e}");
                        Task::none()
                    }
                }
            }
            Msg::Sent(result) => match result {
                Ok(()) => self.poll_after(READ_BACK),
                Err(e) => {
                    tracing::warn!("spotify connect: command failed: {e}");
                    let name = self
                        .remote()
                        .map_or_else(|| "The device".to_string(), |r| r.device.name.clone());
                    self.toast(format!("{name} didn't respond: {e}"));
                    if let Some(r) = self.ui.connect.remote.as_mut() {
                        r.hold = Instant::now();
                    }
                    self.poll_now()
                }
            },
            Msg::Seek(f) => {
                let Some(r) = self.ui.connect.remote.as_mut() else {
                    return Task::none();
                };
                let ms = (f64::from(f.clamp(0.0, 1.0)) * r.duration() * 1000.0) as u64;
                r.playback.progress_ms = ms;
                r.at = Instant::now();
                self.send_remote(vec![Command::SeekMs(ms)])
            }
            Msg::Volume(f) => {
                let Some(r) = self.ui.connect.remote.as_mut() else {
                    return Task::none();
                };
                let v = (f.clamp(0.0, 1.0) * 100.0).round() as u8;
                r.device.volume = Some(v);
                self.send_remote(vec![Command::Volume(v)])
            }
            Msg::ToggleShuffle => {
                let Some(r) = self.ui.connect.remote.as_mut() else {
                    return Task::none();
                };
                r.playback.shuffle = !r.playback.shuffle;
                let on = r.playback.shuffle;
                self.send_remote(vec![Command::Shuffle(on)])
            }
            Msg::CycleRepeat => {
                let Some(r) = self.ui.connect.remote.as_mut() else {
                    return Task::none();
                };
                r.playback.repeat = r.playback.repeat.next();
                let mode = r.playback.repeat;
                self.send_remote(vec![Command::Repeat(mode)])
            }
        }
    }

    /// A reading of Spotify's player state came in.
    fn on_player_state(&mut self, state: Option<Playback>, own: Option<&str>) -> Task<Message> {
        let now = Instant::now();
        let elsewhere = state
            .as_ref()
            .and_then(|s| s.device.clone())
            .filter(|d| !d.is_own(own));
        let Some(r) = self.ui.connect.remote.as_mut() else {
            // Not controlling anything: follow a device that plays while nothing plays here
            // (or one that's merely active, before anything played here this session), unless
            // the user came back from it.
            let playing = state.as_ref().is_some_and(|s| s.playing);
            let has_track = state.as_ref().is_some_and(|s| s.track.is_some());
            let follow = playing || (has_track && !self.ui.connect.played_here);
            match elsewhere {
                Some(d) if follow && !d.restricted => {
                    if self.ui.connect.dismissed.as_deref() == Some(d.id.as_str())
                        || self.player.playing
                        || self.player.loading
                    {
                        return Task::none();
                    }
                    let name = d.name.clone();
                    self.attach(d);
                    let r = self.ui.connect.remote.as_mut().expect("just attached");
                    r.playback = state.expect("checked");
                    r.at = now;
                    self.toast(format!("Showing Spotify on {name}"));
                }
                // The device the user came back from stopped: following it again is fine.
                _ if !playing => self.ui.connect.dismissed = None,
                _ => {}
            }
            return Task::none();
        };
        if now < r.hold {
            return Task::none();
        }
        match (state, elsewhere) {
            (Some(state), Some(device)) => {
                r.gone = 0;
                r.device = device;
                r.playback = state;
                r.at = now;
            }
            // Mosaic's own player took over (playing a track here).
            (Some(_), None) => {
                self.ui.connect.remote = None;
            }
            // No device is active any more.
            (None, _) => {
                r.gone += 1;
                r.playback.playing = false;
                if r.gone >= GONE_AFTER {
                    let name = r.device.name.clone();
                    self.ui.connect.remote = None;
                    self.toast(format!("{name} stopped playing Spotify"));
                }
            }
        }
        Task::none()
    }

    /// Moves playback to `device`: a Spotify track playing here carries on there from the same
    /// place with what follows it in the queue; anything else pauses here.
    fn hand_over(&mut self, device: Device) -> Task<Message> {
        let mut tasks = Vec::new();
        // Back from another remote first.
        if self.ui.connect.remote.is_some() {
            tasks.push(self.detach(true));
        }
        let local = self.player.track.clone();
        let live = self.player.playing || self.player.loading;
        let position = self.display_position();
        let window = local
            .as_ref()
            .filter(|t| t.source == Source::Spotify && live)
            .and_then(|_| {
                let index = self.player.queue.index.max(0) as usize;
                playable_window(&self.player.queue.list, index)
            });
        let name = device.name.clone();
        let active = device.active;
        let id = device.id.clone();
        if let Some((uris, offset)) = window {
            tasks.push(self.player_input(PlayerInput::Release));
            tasks.push(stop_own_player(&self.services));
            self.attach(device);
            let mut commands = vec![Command::PlayUris { uris, offset }];
            if position > 1.0 {
                commands.push(Command::SeekMs((position * 1000.0) as u64));
            }
            if let Some(r) = self.ui.connect.remote.as_mut() {
                r.playback.track = local;
                r.playback.playing = true;
                r.playback.progress_ms = (position * 1000.0) as u64;
            }
            tasks.push(self.send_remote(commands));
        } else {
            if live {
                tasks.push(self.player_input(PlayerInput::Toggle));
            }
            self.attach(device);
            if active {
                tasks.push(self.poll_now());
            } else {
                // Make it the active device; it keeps whatever it last played, paused.
                let services = self.services.clone();
                tasks.push(Task::perform(
                    async move { services.spotify_transfer(&id, false).await.map_err(err) },
                    |r| Message::Connect(Msg::Sent(r)),
                ));
            }
        }
        self.toast(format!("Playing on {name}"));
        Task::batch(tasks)
    }

    /// "This computer": stop controlling the remote device. A Spotify track it was playing
    /// carries on here from the same place.
    fn come_back(&mut self) -> Task<Message> {
        let Some(r) = self.ui.connect.remote.as_ref() else {
            return Task::none();
        };
        let now = Instant::now();
        let carry = r
            .playback
            .track
            .clone()
            .filter(|t| r.playback.playing && t.source == Source::Spotify && t.uri.is_some());
        let position = r.position(now);
        let pause = self.detach(true);
        let Some(track) = carry else {
            return pause;
        };
        let here = if self.player.track.as_ref().map(|t| &t.id) == Some(&track.id) {
            Task::batch([
                self.player_input(PlayerInput::Seek(position)),
                self.player_input(PlayerInput::Toggle),
            ])
        } else {
            let restore = self.player_input(PlayerInput::Restore(Session {
                queue: Some(vec![track]),
                index: Some(0),
                position: Some(position),
                ..Session::default()
            }));
            Task::batch([restore, self.player_input(PlayerInput::Toggle)])
        };
        Task::batch([pause, here])
    }

    /// A player input while a remote device is controlled: what it does there, or `None` to
    /// let Mosaic's own player have it.
    pub(crate) fn remote_input(&mut self, input: &PlayerInput) -> Option<Task<Message>> {
        let r = self.ui.connect.remote.as_mut()?;
        let now = Instant::now();
        let command = match input {
            PlayerInput::Toggle => {
                let resume = !r.playback.playing;
                r.playback.progress_ms = (r.position(now) * 1000.0) as u64;
                r.at = now;
                r.playback.playing = resume;
                if resume {
                    Command::Resume
                } else {
                    Command::Pause
                }
            }
            PlayerInput::Stop => {
                r.playback.progress_ms = (r.position(now) * 1000.0) as u64;
                r.at = now;
                r.playback.playing = false;
                Command::Pause
            }
            PlayerInput::Next => Command::Next,
            PlayerInput::Prev => {
                // Like Mosaic's own Previous: past a few seconds, back to the start.
                if r.position(now) > 3.0 {
                    r.playback.progress_ms = 0;
                    r.at = now;
                    Command::SeekMs(0)
                } else {
                    Command::Previous
                }
            }
            PlayerInput::Seek(secs) => {
                let ms = (secs.max(0.0) * 1000.0) as u64;
                r.playback.progress_ms = ms;
                r.at = now;
                Command::SeekMs(ms)
            }
            PlayerInput::SetVolume(v) => {
                let v = (v.clamp(0.0, 1.0) * 100.0).round() as u8;
                if r.device.volume.is_none() {
                    let name = r.device.name.clone();
                    self.toast(format!("{name} doesn't let Spotify change its volume"));
                    return Some(Task::none());
                }
                r.device.volume = Some(v);
                Command::Volume(v)
            }
            PlayerInput::ToggleShuffle => return Some(self.on_connect(Msg::ToggleShuffle)),
            PlayerInput::CycleRepeat => return Some(self.on_connect(Msg::CycleRepeat)),
            PlayerInput::Play(track, list) => {
                let list = list.clone().unwrap_or_else(|| vec![track.clone()]);
                let index = list.iter().position(|t| t.id == track.id).unwrap_or(0);
                return Some(self.remote_play(&list, index, track));
            }
            PlayerInput::PlayIndex(i) => {
                let list = self.player.queue.list.clone();
                let track = list.get(*i)?.clone();
                return Some(self.remote_play(&list, *i, &track));
            }
            PlayerInput::AddToQueue(t) | PlayerInput::PlayNext(t)
                if t.source == Source::Spotify && t.uri.is_some() =>
            {
                let uri = t.uri.clone().unwrap_or_default();
                let name = r.device.name.clone();
                self.toast(format!("Added to the queue on {name}"));
                Command::Queue(uri)
            }
            // Starting something of Mosaic's own plays it here.
            PlayerInput::StartRadio(_) => {
                let pause = self.detach(true);
                self.toast("Playing on this computer");
                return Some(Task::batch([pause, self.player_input(input.clone())]));
            }
            _ => return None,
        };
        Some(self.send_remote(vec![command]))
    }

    /// Plays `list` from `index` on the remote device when it's a Spotify track; anything else
    /// plays here, and the remote device pauses.
    fn remote_play(&mut self, list: &[Track], index: usize, track: &Track) -> Task<Message> {
        match playable_window(list, index) {
            Some((uris, offset)) => {
                if let Some(r) = self.ui.connect.remote.as_mut() {
                    r.playback.track = Some(track.clone());
                    r.playback.progress_ms = 0;
                    r.playback.playing = true;
                    r.at = Instant::now();
                }
                self.send_remote(vec![Command::PlayUris { uris, offset }])
            }
            None => {
                let pause = self.detach(true);
                self.toast("Only Spotify tracks can play on another device; playing here");
                let input = match self.player.queue.list.get(index) {
                    Some(t)
                        if t.id == track.id
                            && list.len() == self.player.queue.list.len()
                            && list
                                .iter()
                                .zip(&self.player.queue.list)
                                .all(|(a, b)| a.id == b.id) =>
                    {
                        PlayerInput::PlayIndex(index)
                    }
                    _ => PlayerInput::Play(track.clone(), Some(list.to_vec())),
                };
                Task::batch([pause, self.player_input(input)])
            }
        }
    }

    /// The seek bar's fraction for the remote device.
    fn remote_fraction(&self, r: &Remote) -> (f64, f64, f32) {
        let current = r.position(self.now);
        let duration = r.duration();
        let f = if duration > 0.0 {
            (current / duration) as f32
        } else {
            0.0
        };
        (current, duration, f)
    }

    /// The player bar's Connect button.
    pub(crate) fn devices_button(&self, p: Palette) -> Option<Element<'_, Message>> {
        if !self.connect_available() {
            return None;
        }
        let on = self.ui.connect.remote.is_some() || self.ui.connect.picker;
        let label = match self.remote() {
            Some(r) => format!("Playing on {}", r.device.name),
            None => "Play on another device".into(),
        };
        Some(tip(
            button(container(icon(Icon::Sensors, 22.0)).center(Length::Fill))
                .width(40)
                .height(40)
                .padding(0)
                .style(styles::icon_button(p, on))
                .on_press(Message::Connect(Msg::TogglePicker)),
            label,
            p,
        ))
    }

    /// The player bar while a remote device is controlled.
    pub(crate) fn remote_bar<'a>(&'a self, r: &'a Remote, p: Palette) -> Element<'a, Message> {
        let bar_h = self.settings().bar_height as f32;
        let thumb = (bar_h - 36.0).clamp(44.0, 120.0);
        let compact = bar_h - 16.0 < 84.0;
        let pb = &r.playback;
        let where_ = row![
            icon(Icon::Sensors, 14.0).color(p.primary),
            text(format!("Playing on {}", r.device.name))
                .size(12)
                .color(p.primary)
                .wrapping(text::Wrapping::None),
        ]
        .spacing(4)
        .align_y(Alignment::Center);
        let now: Element<'_, Message> = match &pb.track {
            Some(track) => {
                let key = appear::key_of(&track.id);
                row![
                    appear::enter(
                        self.art(super::artwork_of(track), thumb, 16.0),
                        key,
                        0,
                        10,
                        true
                    ),
                    appear::enter(
                        container(column![
                            container(
                                text(track.title.clone())
                                    .size(16)
                                    .wrapping(text::Wrapping::None)
                            )
                            .clip(true),
                            container(
                                text(track.artist.clone())
                                    .size(14)
                                    .style(styles::muted(p))
                                    .wrapping(text::Wrapping::None)
                            )
                            .clip(true),
                            where_,
                        ])
                        .width(Length::Shrink),
                        key,
                        1,
                        10,
                        false
                    ),
                ]
                .spacing(12)
                .align_y(Alignment::Center)
                .into()
            }
            None => row![
                container(icon(Icon::Sensors, 24.0).color(p.on_surface_variant))
                    .center(thumb.min(56.0))
                    .style(styles::fill(p.surface_container_highest, 16.0)),
                column![
                    text(r.device.name.clone()).size(16),
                    text(if pb.playing {
                        "Playing something Mosaic can't show"
                    } else {
                        "Nothing playing there yet"
                    })
                    .size(14)
                    .style(styles::muted(p)),
                    where_,
                ]
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .into(),
        };

        let (current, duration, fraction) = self.remote_fraction(r);
        let toggle = Message::Player(PlayerInput::Toggle);
        let play = tip(
            button(
                container(appear::pop(
                    icon(
                        if pb.playing {
                            Icon::Pause
                        } else {
                            Icon::PlayArrow
                        },
                        32.0,
                    )
                    .color(p.on_primary),
                    0,
                    u64::from(pb.playing),
                ))
                .center(Length::Fill),
            )
            .width(if compact { 52 } else { 64 })
            .height(if compact { 44 } else { 56 })
            .padding(0)
            .style(move |_, status| button::Style {
                background: Some(
                    if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                        crate::theme::mix(iced::Color::WHITE, p.primary, 0.08)
                    } else {
                        p.primary
                    }
                    .into(),
                ),
                text_color: p.on_primary,
                border: iced::border::rounded(if pb.playing { 28.0 } else { 18.0 }),
                ..button::Style::default()
            })
            .on_press(toggle),
            if pb.playing { "Pause" } else { "Play" }.into(),
            p,
        );
        let skip = |glyph: Icon, label: &str, input: PlayerInput| {
            let size = if compact { 40 } else { 48 };
            tip(
                button(container(icon(glyph, 30.0).color(p.on_surface)).center(Length::Fill))
                    .width(size)
                    .height(size)
                    .padding(0)
                    .style(styles::icon_button(p, false))
                    .on_press(Message::Player(input)),
                label.into(),
                p,
            )
        };
        let mut transport = row![].spacing(6).align_y(Alignment::Center);
        if !compact {
            transport = transport.push(small_btn(
                icon(Icon::Shuffle, 22.0),
                "Shuffle (S)",
                pb.shuffle,
                p,
                Message::Connect(Msg::ToggleShuffle),
            ));
        }
        transport = transport
            .push(skip(Icon::SkipPrevious, "Previous", PlayerInput::Prev))
            .push(container(play).padding([0, 4]))
            .push(skip(Icon::SkipNext, "Next", PlayerInput::Next));
        if !compact {
            transport = transport.push(small_btn(
                icon(
                    if pb.repeat == Repeat::Track {
                        Icon::RepeatOne
                    } else {
                        Icon::Repeat
                    },
                    22.0,
                ),
                "Repeat (R)",
                pb.repeat != Repeat::Off,
                p,
                Message::Connect(Msg::CycleRepeat),
            ));
        }
        let moving = pb.playing && duration > 0.0;
        let motion = Some(crate::widgets::wavy_slider::Motion {
            at: self.now,
            rate: if moving { (1.0 / duration) as f32 } else { 0.0 },
            epoch: self.epoch,
        });
        let seek = row![
            container(text(fmt_secs(current)).size(12).style(styles::muted(p)))
                .width(36)
                .align_x(iced::alignment::Horizontal::Right),
            wavy_slider(
                fraction,
                if pb.playing { 1.0 } else { 0.02 },
                motion,
                p,
                |f| Message::Connect(Msg::Seek(f))
            ),
            container(text(fmt_secs(duration)).size(12).style(styles::muted(p))).width(36),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        let controls = column![transport, seek]
            .align_x(Alignment::Center)
            .width(Length::Fill);

        let mut tools = row![].spacing(4).align_y(Alignment::Center);
        if let Some(b) = self.devices_button(p) {
            tools = tools.push(b);
        }
        if let Some(v) = r.device.volume {
            let glyph = if v == 0 {
                Icon::VolumeOff
            } else if v < 50 {
                Icon::VolumeDown
            } else {
                Icon::VolumeUp
            };
            tools = tools.push(
                row![
                    container(icon(glyph, 22.0)).center(40),
                    container(flat_slider(f32::from(v) / 100.0, p, |f| {
                        Message::Connect(Msg::Volume(f))
                    }))
                    .width(104),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            );
        }

        container(
            row![
                container(now).width(Length::FillPortion(10)).clip(true),
                container(controls).width(Length::FillPortion(13)),
                container(tools)
                    .width(Length::FillPortion(10))
                    .align_x(iced::alignment::Horizontal::Right),
            ]
            .spacing(24)
            .align_y(Alignment::Center),
        )
        .padding([8, 24])
        .width(Length::Fill)
        .height(bar_h)
        .center_y(bar_h)
        .style(styles::glass(p))
        .into()
    }

    /// The device picker, unfolding above the player bar.
    pub(crate) fn connect_overlay(&self, t: f32, p: Palette) -> Element<'_, Message> {
        let c = &self.ui.connect;
        let current = c.remote.as_ref().map(|r| r.device.id.as_str());
        let entry = |glyph: Icon,
                     name: String,
                     detail: String,
                     selected: bool,
                     msg: Message|
         -> Element<'_, Message> {
            let ink = if selected { p.primary } else { p.on_surface };
            button(
                row![
                    container(icon(glyph, 22.0).color(ink))
                        .center(40)
                        .style(styles::fill(
                            if selected {
                                crate::theme::alpha(p.primary, 0.14)
                            } else {
                                p.surface_container_highest
                            },
                            20.0
                        )),
                    column![
                        text(name).size(15).color(ink),
                        text(detail).size(12).style(styles::muted(p)),
                    ]
                    .width(Length::Fill),
                    if selected {
                        Element::from(icon(Icon::Check, 20.0).color(p.primary))
                    } else {
                        Space::new().width(20).into()
                    },
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([8, 10])
            .style(styles::plain(p, 14.0))
            .on_press(msg)
            .into()
        };
        let mut list = column![entry(
            Icon::GraphicEq,
            "This computer".into(),
            "Mosaic".into(),
            current.is_none(),
            Message::Connect(Msg::Pick(None)),
        )]
        .spacing(2);
        for d in &c.devices {
            let selected = current == Some(d.id.as_str());
            let mut detail = kind_label(&d.kind).to_string();
            if d.active {
                detail.push_str(" · active");
            }
            if d.restricted {
                detail.push_str(" · can't be controlled");
            }
            list = list.push(entry(
                Icon::Sensors,
                d.name.clone(),
                detail,
                selected,
                Message::Connect(Msg::Pick(Some(d.clone()))),
            ));
        }
        let footer: Element<'_, Message> = if c.loading {
            text("Looking for devices…")
                .size(13)
                .style(styles::muted(p))
                .into()
        } else if !c.error.is_empty() {
            text(c.error.clone())
                .size(13)
                .style(styles::error_text(p))
                .into()
        } else if c.devices.is_empty() {
            text("No other devices. Open Spotify on your phone or speaker and it shows up here.")
                .size(13)
                .style(styles::muted(p))
                .into()
        } else {
            Space::new().height(0).into()
        };
        let popover = container(
            column![
                text("Play on").size(14).color(p.on_surface_variant),
                list,
                footer,
            ]
            .spacing(10),
        )
        .padding(14)
        .width(340)
        .max_height(480.0 * ease_out(t))
        .clip(true)
        .style(styles::popup(p, 24.0));
        let bar = self.settings().bar_height as f32;
        let right = if c.remote.is_some() { 170.0 } else { 160.0 };
        let placed = container(mouse_area(popover).on_press(Message::Nop))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Right)
            .align_y(iced::alignment::Vertical::Bottom)
            .padding(iced::Padding {
                right,
                bottom: bar + 16.0 + 18.0 - 16.0 * (1.0 - t),
                ..iced::Padding::ZERO
            });
        stack![
            mouse_area(Space::new().width(Length::Fill).height(Length::Fill))
                .on_press(Message::Connect(Msg::ClosePicker)),
            placed
        ]
        .into()
    }
}

/// Mosaic's own Spotify device id, if its player is running.
async fn own_device(services: &mosaic_services::Services) -> Option<String> {
    #[cfg(feature = "spotify")]
    {
        services.spotify_own_device().await
    }
    #[cfg(not(feature = "spotify"))]
    {
        let _ = services;
        None
    }
}

/// Stops Mosaic's own Spotify player without it reporting the track as finished.
fn stop_own_player(services: &mosaic_services::Services) -> Task<Message> {
    #[cfg(feature = "spotify")]
    {
        let services = services.clone();
        Task::future(async move {
            if let Some(pb) = services.spotify_playback_current().await {
                pb.stop();
            }
        })
        .discard()
    }
    #[cfg(not(feature = "spotify"))]
    {
        let _ = services;
        Task::none()
    }
}

fn tip<'a>(
    content: impl Into<Element<'a, Message>>,
    label: String,
    p: Palette,
) -> Element<'a, Message> {
    tooltip(
        content,
        container(text(label).size(12))
            .padding([4, 8])
            .style(styles::popup(p, 8.0)),
        tooltip::Position::Top,
    )
    .gap(6)
    .into()
}

fn small_btn<'a>(
    glyph: impl Into<Element<'a, Message>>,
    label: &str,
    on: bool,
    p: Palette,
    msg: Message,
) -> Element<'a, Message> {
    tip(
        button(container(glyph).center(Length::Fill))
            .width(40)
            .height(40)
            .padding(0)
            .style(styles::icon_button(p, on))
            .on_press(msg),
        label.into(),
        p,
    )
}

fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device() -> Device {
        Device {
            id: "d".into(),
            name: "Pixel".into(),
            kind: "Smartphone".into(),
            active: true,
            volume: Some(50),
            restricted: false,
        }
    }

    #[test]
    fn position_runs_on_while_playing_and_stops_at_the_end() {
        let now = Instant::now();
        let mut r = Remote::new(device(), now);
        r.playback.track = Some(
            serde_json::from_value(serde_json::json!({
                "id": "sp:x", "source": "spotify", "title": "t", "artist": "a", "duration": 10000
            }))
            .unwrap(),
        );
        r.playback.progress_ms = 4000;
        r.playback.playing = true;
        assert!((r.position(now + Duration::from_secs(2)) - 6.0).abs() < 1e-6);
        assert_eq!(r.position(now + Duration::from_secs(60)), 10.0);
        r.playback.playing = false;
        assert!((r.position(now + Duration::from_secs(2)) - 4.0).abs() < 1e-6);
    }

    #[test]
    fn device_kinds_read_plainly() {
        assert_eq!(kind_label("Smartphone"), "Phone");
        assert_eq!(kind_label("CastAudio"), "Cast device");
        assert_eq!(kind_label("Hologram"), "Hologram");
    }
}
