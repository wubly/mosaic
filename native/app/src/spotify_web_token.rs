//! `mosaic --spotify-web-token`: a system web view (WebView2 on Windows, WKWebView on macOS)
//! showing Spotify's own web player, open.spotify.com, in its own profile. It reports the access
//! token the page itself sends to Spotify, which Spotify's song radio accepts where the token of
//! Mosaic's own Spotify app is refused. See `mosaic_services::spotify::radio`.
//!
//! Protocol: the first stdin line is a JSON config `{ "data_dir", "visible" }`. Hidden, the
//! window reports the first token and exits. Visible, it's a sign-in window: it shows Spotify's
//! log-in page and exits once the page has a token for a signed-in account. It prints JSON lines:
//! `{"event":"token","authorization":"Bearer …","client_token":…,"signed_in":bool}`,
//! `{"event":"cancelled"}` (window closed) or `{"event":"error","message":…}`. It also exits when
//! stdin closes.

#[cfg(all(feature = "spotify", any(windows, target_os = "macos")))]
pub fn run() -> anyhow::Result<()> {
    imp::run()
}

#[cfg(not(all(feature = "spotify", any(windows, target_os = "macos"))))]
pub fn run() -> anyhow::Result<()> {
    anyhow::bail!("Spotify's web player window is not supported on this platform")
}

#[cfg(all(feature = "spotify", any(windows, target_os = "macos")))]
mod imp {
    use std::io::{BufRead, Write};
    use std::time::{Duration, Instant};

    use tao::dpi::LogicalSize;
    use tao::event::{Event, StartCause, WindowEvent};
    use tao::event_loop::{ControlFlow, EventLoopBuilder};
    use tao::window::WindowBuilder;
    use wry::{WebContext, WebViewBuilder};

    /// Spotify's web player refuses browsers it doesn't know; present as plain Edge.
    const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
         (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0";
    const PLAYER: &str = "https://open.spotify.com/";
    const SIGN_IN: &str =
        "https://accounts.spotify.com/login?continue=https%3A%2F%2Fopen.spotify.com%2F";
    /// A hidden window that finds no token by then gives up.
    const HIDDEN_TIMEOUT: Duration = Duration::from_secs(40);

    /// Runs before the page's own scripts: watches the headers the page puts on its requests
    /// and posts the bearer token (with the client token, when it has one) to the host. A new
    /// token (after signing in) is posted again.
    const HOOK: &str = r#"
(() => {
  if (window.__mosaicHook) return;
  window.__mosaicHook = true;
  let auth = null, client = null, posted = null, timer = null;
  const post = () => {
    timer = null;
    const key = auth + "|" + client;
    if (!auth || key === posted) return;
    posted = key;
    try { window.ipc.postMessage(JSON.stringify({ authorization: auth, client_token: client })); } catch (e) {}
  };
  const note = (a, c) => {
    if (a && /^Bearer\s+\S/.test(a) && a !== auth) auth = a;
    if (c && c !== client) client = c;
    if (!auth) return;
    if (client) post(); else if (!timer) timer = setTimeout(post, 3000);
  };
  const grab = (h) => {
    let a = null, c = null;
    try {
      const pairs = h instanceof Headers ? [...h.entries()]
        : Array.isArray(h) ? h : h ? Object.entries(h) : [];
      for (const [k, v] of pairs) {
        const n = String(k).toLowerCase();
        if (n === "authorization") a = String(v);
        if (n === "client-token") c = String(v);
      }
    } catch (e) {}
    note(a, c);
  };
  const fetch0 = window.fetch;
  window.fetch = function (input, init) {
    try {
      if (input instanceof Request) grab(input.headers);
      if (init && init.headers) grab(init.headers);
    } catch (e) {}
    return fetch0.apply(this, arguments);
  };
  const set0 = XMLHttpRequest.prototype.setRequestHeader;
  XMLHttpRequest.prototype.setRequestHeader = function (k, v) {
    try { grab([[k, v]]); } catch (e) {}
    return set0.apply(this, arguments);
  };
})();
"#;

    fn emit(value: serde_json::Value) {
        let mut out = std::io::stdout();
        let _ = writeln!(out, "{value}");
        let _ = out.flush();
    }

    fn fail(message: &str) -> ! {
        emit(serde_json::json!({ "event": "error", "message": message }));
        std::process::exit(1);
    }

    #[derive(Debug)]
    enum Ev {
        Token(String),
    }

    pub fn run() -> anyhow::Result<()> {
        let mut first = String::new();
        std::io::stdin().lock().read_line(&mut first)?;
        let config: serde_json::Value = match serde_json::from_str(first.trim()) {
            Ok(v) => v,
            Err(e) => fail(&format!("bad web player config: {e}")),
        };
        let data_dir = config["data_dir"].as_str().map(std::path::PathBuf::from);
        let visible = config["visible"].as_bool().unwrap_or(false);

        // Mosaic closes our stdin to stop us (and it closes by itself if Mosaic dies).
        std::thread::spawn(|| {
            let mut sink = String::new();
            loop {
                sink.clear();
                match std::io::stdin().lock().read_line(&mut sink) {
                    Ok(0) | Err(_) => std::process::exit(0),
                    Ok(_) => {}
                }
            }
        });

        #[allow(unused_mut)]
        let mut event_loop = EventLoopBuilder::<Ev>::with_user_event().build();
        #[cfg(target_os = "macos")]
        if !visible {
            use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
            event_loop.set_activation_policy(ActivationPolicy::Prohibited);
        }
        let proxy = event_loop.create_proxy();

        let window = WindowBuilder::new()
            .with_title("Sign in to Spotify")
            .with_inner_size(LogicalSize::new(480.0, 720.0))
            .with_visible(false)
            .with_focused(visible);
        #[cfg(windows)]
        let window = {
            use tao::platform::windows::WindowBuilderExtWindows;
            window.with_skip_taskbar(!visible)
        };
        let window = match window.build(&event_loop) {
            Ok(w) => w,
            Err(e) => fail(&format!("could not create the window: {e}")),
        };
        if visible {
            if let Some(m) = window
                .current_monitor()
                .or_else(|| window.primary_monitor())
            {
                let (ms, ws, mp) = (m.size(), window.outer_size(), m.position());
                window.set_outer_position(tao::dpi::PhysicalPosition::new(
                    mp.x + (ms.width.saturating_sub(ws.width) / 2) as i32,
                    mp.y + (ms.height.saturating_sub(ws.height) / 2) as i32,
                ));
            }
            window.set_visible(true);
            window.set_focus();
        }

        let mut context = WebContext::new(data_dir);
        let builder = WebViewBuilder::new_with_web_context(&mut context)
            .with_url(if visible { SIGN_IN } else { PLAYER })
            .with_user_agent(USER_AGENT)
            .with_initialization_script(HOOK)
            // The page has no use for sound here; Mosaic plays through its own player.
            .with_autoplay(false)
            .with_devtools(false)
            .with_ipc_handler(move |req| {
                let _ = proxy.send_event(Ev::Token(req.body().clone()));
            });
        let webview = match builder.build(&window) {
            Ok(w) => w,
            Err(e) => {
                let hint = if cfg!(windows) {
                    " (is the Microsoft Edge WebView2 Runtime installed?)"
                } else {
                    ""
                };
                fail(&format!("could not create the web view: {e}{hint}"))
            }
        };

        let started = Instant::now();
        event_loop.run(move |event, _, control_flow| {
            *control_flow = if visible {
                ControlFlow::Wait
            } else {
                ControlFlow::WaitUntil(started + HIDDEN_TIMEOUT)
            };
            match event {
                Event::WindowEvent {
                    event: WindowEvent::CloseRequested,
                    ..
                } => {
                    emit(serde_json::json!({ "event": "cancelled" }));
                    *control_flow = ControlFlow::Exit;
                }
                Event::NewEvents(StartCause::ResumeTimeReached { .. }) if !visible => {
                    fail("Spotify's web player sent no token");
                }
                Event::UserEvent(Ev::Token(body)) => {
                    let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) else {
                        return;
                    };
                    let Some(auth) = v["authorization"].as_str() else {
                        return;
                    };
                    // `sp_dc` is the web player's signed-in session cookie.
                    let signed_in = webview
                        .cookies_for_url("https://open.spotify.com")
                        .is_ok_and(|cs| cs.iter().any(|c| c.name() == "sp_dc"));
                    if visible && !signed_in {
                        return;
                    }
                    emit(serde_json::json!({
                        "event": "token",
                        "authorization": auth,
                        "client_token": v["client_token"].as_str(),
                        "signed_in": signed_in,
                    }));
                    *control_flow = ControlFlow::Exit;
                }
                _ => {}
            }
        });
    }
}
