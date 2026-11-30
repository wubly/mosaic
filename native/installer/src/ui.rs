//! The setup window: one small dark window in Mosaic's colours.

use std::path::PathBuf;

use iced::futures::channel::mpsc;
use iced::widget::{
    button, checkbox, column, container, image, mouse_area, progress_bar, row, space, text, Column,
};
use iced::{
    alignment, border, window, Alignment, Background, Border, Color, Element, Font, Length,
    Subscription, Task, Theme,
};

use crate::ops::{self, Desktop, InstallOptions, VERSION};
use crate::system::{self, Existing, EXE};

const ICON: &[u8] = include_bytes!("../../assets/icon.png");
const FONT: &[u8] = include_bytes!("../../assets/fonts/RobotoFlex.ttf");
const SYMBOLS_FONT: &[u8] = include_bytes!("../../assets/fonts/MosaicSymbols-filled.ttf");
const SYMBOLS: Font = Font::with_name("Mosaic Symbols Filled");
// Material Symbols codepoints, as app/src/widgets/icon_codes.rs has them.
const GLYPH_MINIMIZE: char = '\u{e15b}';
const GLYPH_CLOSE: char = '\u{e5cd}';
/// Same as the main window's.
const TITLEBAR: f32 = 40.0;

/// Mosaic's default dark palette (app/src/theme/palette.rs).
mod c {
    use iced::Color;
    const fn hex(v: u32) -> Color {
        Color::from_rgb(
            ((v >> 16) & 0xff) as f32 / 255.0,
            ((v >> 8) & 0xff) as f32 / 255.0,
            (v & 0xff) as f32 / 255.0,
        )
    }
    pub const PRIMARY: Color = hex(0xd0bcff);
    pub const ON_PRIMARY: Color = hex(0x381e72);
    pub const SURFACE: Color = hex(0x141218);
    pub const ON_SURFACE: Color = hex(0xe6e0e9);
    pub const ON_SURFACE_VARIANT: Color = hex(0xcac4d0);
    pub const CONTAINER: Color = hex(0x211f26);
    pub const CONTAINER_HIGH: Color = hex(0x2b2930);
    pub const CONTAINER_HIGHEST: Color = hex(0x36343b);
    pub const OUTLINE: Color = hex(0x938f99);
    pub const ERROR: Color = hex(0xf2b8b5);
}

pub enum Start {
    Install {
        dir: PathBuf,
        existing: Option<Existing>,
    },
    PassiveInstall {
        opts: InstallOptions,
        launch: bool,
    },
    Uninstall {
        dir: PathBuf,
        passive: bool,
    },
}

pub fn run(start: Start) -> anyhow::Result<()> {
    let icon = window::icon::from_file_data(ICON, None).ok();
    let failed = std::sync::Arc::new(std::sync::Mutex::new(None::<String>));
    let failed_out = failed.clone();
    let start = std::sync::Mutex::new(Some(start));
    iced::application(
        move || {
            let start = start.lock().unwrap().take().expect("booted once");
            Setup::new(start, failed.clone())
        },
        Setup::update,
        Setup::view,
    )
    .title("Mosaic Setup")
    .theme(|_: &Setup| Theme::Dark)
    .subscription(Setup::subscription)
    .font(FONT)
    .font(SYMBOLS_FONT)
    .default_font(Font::with_name("Roboto Flex"))
    .window(window::Settings {
        size: iced::Size::new(560.0, 440.0),
        resizable: false,
        // Our own title bar, as in the main window.
        decorations: false,
        icon,
        ..window::Settings::default()
    })
    .centered()
    // Closing goes through `Message::Close`, which waits while files are being written.
    .exit_on_close_request(false)
    .run()?;
    // A passive run reports a failure through the exit code.
    let failed = failed_out.lock().unwrap().take();
    match failed {
        Some(e) => Err(anyhow::anyhow!(e)),
        None => Ok(()),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Install,
    Uninstall,
}

enum Screen {
    Welcome,
    Working { label: String, fraction: f32 },
    Done,
    Failed(String),
}

struct Setup {
    mode: Mode,
    screen: Screen,
    dir: PathBuf,
    existing: Option<Existing>,
    desktop: bool,
    delete_data: bool,
    running: bool,
    /// Passive: no questions, close when done.
    passive: Option<PassiveEnd>,
    failed: std::sync::Arc<std::sync::Mutex<Option<String>>>,
}

#[derive(Clone, Copy)]
struct PassiveEnd {
    launch: bool,
}

#[derive(Clone, Debug)]
enum Message {
    ChangeDir,
    DirPicked(Option<PathBuf>),
    Desktop(bool),
    DeleteData(bool),
    Start,
    Progress(Event),
    Launch,
    Close,
    DragWindow,
    Minimize,
}

#[derive(Clone, Debug)]
enum Event {
    Step(String, f32),
    Finished(Result<(), String>),
}

impl Setup {
    fn new(
        start: Start,
        failed: std::sync::Arc<std::sync::Mutex<Option<String>>>,
    ) -> (Self, Task<Message>) {
        let base = |mode, dir: PathBuf, existing| Setup {
            mode,
            running: system::is_running(&dir.join(EXE)),
            screen: Screen::Welcome,
            dir,
            existing,
            desktop: true,
            delete_data: false,
            passive: None,
            failed,
        };
        match start {
            Start::Install { dir, existing } => {
                let mut s = base(Mode::Install, dir, existing);
                // On an update, keep the desktop shortcut as the user left it.
                if s.existing.is_some() {
                    s.desktop = system::desktop_shortcut().is_ok_and(|p| p.exists());
                }
                (s, Task::none())
            }
            Start::PassiveInstall { opts, launch } => {
                let mut s = base(Mode::Install, opts.dir.clone(), None);
                s.passive = Some(PassiveEnd { launch });
                let task = s.work_install(opts);
                (s, task)
            }
            Start::Uninstall { dir, passive } => {
                let mut s = base(Mode::Uninstall, dir, None);
                if passive {
                    s.passive = Some(PassiveEnd { launch: false });
                    let task = s.work_uninstall();
                    return (s, task);
                }
                (s, Task::none())
            }
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ChangeDir => {
                let start = self.dir.parent().map(PathBuf::from).unwrap_or_default();
                Task::perform(
                    async move {
                        rfd::AsyncFileDialog::new()
                            .set_title("Choose where to install Mosaic")
                            .set_directory(start)
                            .pick_folder()
                            .await
                            .map(|h| h.path().to_path_buf())
                    },
                    Message::DirPicked,
                )
            }
            Message::DirPicked(Some(dir)) => {
                // Picking "D:\Apps" installs into "D:\Apps\Mosaic", not loose into D:\Apps.
                let named = dir
                    .file_name()
                    .is_some_and(|n| n.eq_ignore_ascii_case(system::PRODUCT));
                self.dir = if named {
                    dir
                } else {
                    dir.join(system::PRODUCT)
                };
                self.running = system::is_running(&self.dir.join(EXE));
                Task::none()
            }
            Message::DirPicked(None) => Task::none(),
            Message::Desktop(v) => {
                self.desktop = v;
                Task::none()
            }
            Message::DeleteData(v) => {
                self.delete_data = v;
                Task::none()
            }
            Message::Start => match self.mode {
                Mode::Install => self.work_install(InstallOptions {
                    dir: self.dir.clone(),
                    start_menu: true,
                    desktop: if self.desktop {
                        Desktop::Create
                    } else {
                        Desktop::Remove
                    },
                    wait_pid: None,
                    previous_dir: self.existing.as_ref().map(|e| e.dir.clone()),
                }),
                Mode::Uninstall => self.work_uninstall(),
            },
            Message::Progress(Event::Step(label, fraction)) => {
                self.screen = Screen::Working { label, fraction };
                Task::none()
            }
            Message::Progress(Event::Finished(result)) => {
                match (result, self.passive) {
                    (Ok(()), Some(end)) => {
                        if end.launch {
                            let _ = system::launch(&self.dir);
                        }
                        return iced::exit();
                    }
                    (Err(e), Some(_)) => {
                        *self.failed.lock().unwrap() = Some(e.clone());
                        self.screen = Screen::Failed(e);
                    }
                    (Ok(()), None) => self.screen = Screen::Done,
                    (Err(e), None) => self.screen = Screen::Failed(e),
                }
                Task::none()
            }
            Message::Launch => match system::launch(&self.dir) {
                Ok(()) => iced::exit(),
                Err(e) => {
                    self.screen = Screen::Failed(format!("{e:#}"));
                    Task::none()
                }
            },
            // Stopping halfway would leave a broken install.
            Message::Close if matches!(self.screen, Screen::Working { .. }) => Task::none(),
            Message::Close => iced::exit(),
            Message::DragWindow => window::latest().and_then(window::drag),
            Message::Minimize => window::latest().and_then(|id| window::minimize(id, true)),
        }
    }

    fn work_install(&mut self, opts: InstallOptions) -> Task<Message> {
        self.dir = opts.dir.clone();
        self.work(move |report| ops::install(&opts, report))
    }

    fn work_uninstall(&mut self) -> Task<Message> {
        let (dir, delete_data) = (self.dir.clone(), self.delete_data);
        self.work(move |report| ops::uninstall(&dir, delete_data, report))
    }

    /// Runs `job` on a worker thread, streaming its progress into the window.
    fn work(
        &mut self,
        job: impl FnOnce(&mut dyn FnMut(&str, f32)) -> anyhow::Result<()> + Send + 'static,
    ) -> Task<Message> {
        self.screen = Screen::Working {
            label: "Starting…".into(),
            fraction: 0.0,
        };
        let (tx, rx) = mpsc::unbounded();
        std::thread::spawn(move || {
            let mut report = |label: &str, f: f32| {
                let _ = tx.unbounded_send(Event::Step(label.to_string(), f));
            };
            let result = job(&mut report).map_err(|e| format!("{e:#}"));
            let _ = tx.unbounded_send(Event::Finished(result));
        });
        Task::run(rx, Message::Progress)
    }

    fn view(&self) -> Element<'_, Message> {
        let header = row![
            image(image::Handle::from_bytes(ICON)).width(44).height(44),
            column![
                text("Mosaic").size(20).font(bold()).color(c::ON_SURFACE),
                text(format!("Version {VERSION}"))
                    .size(13)
                    .color(c::ON_SURFACE_VARIANT),
            ]
            .spacing(2),
        ]
        .spacing(14)
        .align_y(Alignment::Center);

        let (body, actions) = match (&self.screen, self.mode) {
            (Screen::Welcome, Mode::Install) => self.welcome_install(),
            (Screen::Welcome, Mode::Uninstall) => self.welcome_uninstall(),
            (Screen::Working { label, fraction }, mode) => (
                column![
                    title(match mode {
                        Mode::Install if self.is_update() => "Updating Mosaic",
                        Mode::Install => "Installing Mosaic",
                        Mode::Uninstall => "Uninstalling Mosaic",
                    }),
                    space().height(8),
                    progress_bar(0.0..=1.0, *fraction)
                        .girth(6)
                        .style(|_| progress_bar::Style {
                            background: Background::Color(c::CONTAINER_HIGHEST),
                            bar: Background::Color(c::PRIMARY),
                            border: border::rounded(3),
                        }),
                    body_text(label.clone()),
                ]
                .spacing(12),
                row![],
            ),
            (Screen::Done, Mode::Install) => (
                column![
                    title("Mosaic is ready"),
                    body_text(format!(
                        "Mosaic {VERSION} is installed. You'll find it in the Start menu."
                    )),
                ]
                .spacing(10),
                row![
                    ghost_button("Close", Message::Close),
                    primary_button("Launch Mosaic", Some(Message::Launch)),
                ]
                .spacing(8),
            ),
            (Screen::Done, Mode::Uninstall) => (
                column![
                    title("Mosaic was removed"),
                    body_text(if self.delete_data {
                        "Mosaic, its shortcuts and your library and settings are gone."
                    } else {
                        "Your library and settings were kept, in case you come back."
                    }),
                ]
                .spacing(10),
                row![primary_button("Close", Some(Message::Close))],
            ),
            (Screen::Failed(e), _) => (
                column![
                    title("Something went wrong"),
                    text(e.clone()).size(14).color(c::ERROR),
                ]
                .spacing(10),
                row![primary_button("Close", Some(Message::Close))],
            ),
        };

        let content = column![
            header,
            space().height(28),
            container(body).height(Length::Fill),
            container(actions).align_right(Length::Fill),
        ]
        .padding(iced::Padding {
            top: 12.0,
            ..iced::Padding::new(32.0)
        });

        let page = column![self.titlebar(), container(content).height(Length::Fill),];
        container(page)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(c::SURFACE)),
                text_color: Some(c::ON_SURFACE),
                ..container::Style::default()
            })
            .into()
    }

    /// The main window's title bar (app.rs `titlebar`): mark and name, then the window buttons.
    fn titlebar(&self) -> Element<'_, Message> {
        let brand = row![
            image(image::Handle::from_bytes(ICON)).width(16).height(16),
            text("Mosaic Setup").size(13).color(c::ON_SURFACE_VARIANT),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let drag = mouse_area(
            container(brand)
                .padding(iced::Padding {
                    left: 20.0,
                    ..iced::Padding::ZERO
                })
                .center_y(Length::Fill)
                .width(Length::Fill),
        )
        .on_press(Message::DragWindow);
        let window_button = |glyph: char, msg: Message, close: bool| {
            button(
                container(
                    text(glyph.to_string())
                        .font(SYMBOLS)
                        .size(16)
                        .line_height(1.0)
                        .align_x(alignment::Horizontal::Center),
                )
                .center(Length::Fill),
            )
            .width(46)
            .height(TITLEBAR)
            .padding(0)
            .on_press(msg)
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: hovered.then(|| {
                        Background::Color(if close {
                            Color::from_rgb8(0xc4, 0x2b, 0x1c)
                        } else {
                            Color::from_rgba8(0xff, 0xff, 0xff, 0.1)
                        })
                    }),
                    text_color: if close && hovered {
                        Color::WHITE
                    } else {
                        c::ON_SURFACE_VARIANT
                    },
                    border: Border::default(),
                    ..button::Style::default()
                }
            })
        };
        row![
            drag,
            window_button(GLYPH_MINIMIZE, Message::Minimize, false),
            window_button(GLYPH_CLOSE, Message::Close, true),
        ]
        .height(TITLEBAR)
        .align_y(Alignment::Center)
        .into()
    }

    fn subscription(&self) -> Subscription<Message> {
        window::close_requests().map(|_| Message::Close)
    }

    fn is_update(&self) -> bool {
        self.existing.is_some()
    }

    fn welcome_install(&self) -> (Column<'_, Message>, iced::widget::Row<'_, Message>) {
        let installed = self.existing.as_ref().and_then(|e| e.version.as_deref());
        let (heading, blurb, verb) = match installed.map(|v| ops::compare_versions(VERSION, v)) {
            Some(std::cmp::Ordering::Greater) => (
                "Update Mosaic",
                format!("Mosaic {} is installed. This updates it to {VERSION}; your library and settings stay as they are.", installed.unwrap_or("")),
                "Update",
            ),
            Some(std::cmp::Ordering::Equal) => (
                "Reinstall Mosaic",
                format!("Mosaic {VERSION} is already installed. Reinstalling repairs it and keeps your library and settings."),
                "Reinstall",
            ),
            Some(std::cmp::Ordering::Less) => (
                "Install an older Mosaic",
                format!("A newer Mosaic ({}) is installed. This replaces it with {VERSION}.", installed.unwrap_or("")),
                "Install",
            ),
            None => (
                "Install Mosaic",
                "SoundCloud and your own music in one player. It installs just for you, no admin rights needed.".to_string(),
                "Install",
            ),
        };

        let location = container(
            row![
                text(self.dir.display().to_string())
                    .size(13)
                    .color(c::ON_SURFACE)
                    .wrapping(text::Wrapping::Glyph)
                    .width(Length::Fill),
                ghost_button("Change", Message::ChangeDir),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding(iced::Padding {
            left: 14.0,
            ..iced::Padding::new(6.0)
        })
        .style(|_| container::Style {
            background: Some(Background::Color(c::CONTAINER)),
            border: border::rounded(12),
            ..container::Style::default()
        });

        let mut body = column![
            title(heading),
            body_text(blurb),
            space().height(4),
            location,
            styled_checkbox("Create a desktop shortcut", self.desktop, Message::Desktop),
        ]
        .spacing(10);
        if self.running {
            body = body.push(
                text("Mosaic is open; it will be closed to install.")
                    .size(13)
                    .color(c::PRIMARY),
            );
        }
        let actions = row![
            ghost_button("Cancel", Message::Close),
            primary_button(verb, Some(Message::Start)),
        ]
        .spacing(8);
        (body, actions)
    }

    fn welcome_uninstall(&self) -> (Column<'_, Message>, iced::widget::Row<'_, Message>) {
        let mut body = column![
            title("Uninstall Mosaic"),
            body_text(format!(
                "This removes Mosaic and its shortcuts from {}.",
                self.dir.display()
            ))
            .wrapping(text::Wrapping::WordOrGlyph),
            space().height(4),
            styled_checkbox(
                "Also delete my library, settings and cache",
                self.delete_data,
                Message::DeleteData,
            ),
        ]
        .spacing(10);
        if self.running {
            body = body.push(
                text("Mosaic is open; it will be closed first.")
                    .size(13)
                    .color(c::PRIMARY),
            );
        }
        let actions = row![
            ghost_button("Cancel", Message::Close),
            primary_button("Uninstall", Some(Message::Start)),
        ]
        .spacing(8);
        (body, actions)
    }
}

fn bold() -> Font {
    Font {
        weight: iced::font::Weight::Semibold,
        ..Font::with_name("Roboto Flex")
    }
}

fn title<'a>(s: &'a str) -> iced::widget::Text<'a> {
    text(s).size(22).font(bold()).color(c::ON_SURFACE)
}

fn body_text<'a>(s: impl text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    text(s)
        .size(14)
        .line_height(1.4)
        .color(c::ON_SURFACE_VARIANT)
}

fn primary_button<'a>(label: &'a str, on_press: Option<Message>) -> button::Button<'a, Message> {
    button(
        text(label)
            .size(14)
            .font(bold())
            .align_x(alignment::Horizontal::Center),
    )
    .padding([10, 22])
    .on_press_maybe(on_press)
    .style(|_, status| {
        let fill = match status {
            button::Status::Hovered | button::Status::Pressed => mix(Color::WHITE, c::PRIMARY, 0.1),
            button::Status::Disabled => Color {
                a: 0.38,
                ..c::PRIMARY
            },
            button::Status::Active => c::PRIMARY,
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: c::ON_PRIMARY,
            border: border::rounded(20),
            ..button::Style::default()
        }
    })
}

fn ghost_button<'a>(label: &'a str, on_press: Message) -> button::Button<'a, Message> {
    button(text(label).size(14))
        .padding([10, 18])
        .on_press(on_press)
        .style(|_, status| button::Style {
            background: matches!(status, button::Status::Hovered | button::Status::Pressed)
                .then_some(Background::Color(c::CONTAINER_HIGH)),
            text_color: c::PRIMARY,
            border: border::rounded(20),
            ..button::Style::default()
        })
}

fn styled_checkbox<'a>(
    label: &'a str,
    checked: bool,
    on_toggle: fn(bool) -> Message,
) -> checkbox::Checkbox<'a, Message> {
    checkbox(checked)
        .label(label)
        .on_toggle(on_toggle)
        .size(18)
        .text_size(14)
        .spacing(10)
        .style(move |_, status| {
            let hovered = matches!(status, checkbox::Status::Hovered { .. });
            checkbox::Style {
                background: Background::Color(if checked {
                    c::PRIMARY
                } else if hovered {
                    c::CONTAINER_HIGH
                } else {
                    Color::TRANSPARENT
                }),
                icon_color: c::ON_PRIMARY,
                border: Border {
                    radius: 4.0.into(),
                    width: if checked { 0.0 } else { 2.0 },
                    color: c::OUTLINE,
                },
                text_color: Some(c::ON_SURFACE),
            }
        })
}

/// `a * t + b * (1 - t)`, per channel.
fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::from_rgb(
        a.r * t + b.r * (1.0 - t),
        a.g * t + b.g * (1.0 - t),
        a.b * t + b.b * (1.0 - t),
    )
}
