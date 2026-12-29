use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

const LOGIN_URL: &str =
    "https://accounts.google.com/ServiceLogin?service=youtube&continue=https://music.youtube.com/";
const REFRESH_URL: &str = "https://music.youtube.com/";

#[derive(Clone, Copy)]
enum Mode {
    Login,
    Refresh,
}

struct Args {
    output: PathBuf,
    data_dir: PathBuf,
    mode: Mode,
    hidden: bool,
}

fn parse_args() -> Args {
    let mut output = None;
    let mut data_dir = dirs_like_data_dir();
    let mut mode = Mode::Login;
    let mut hidden = false;
    let mut i = 1;
    let args: Vec<String> = std::env::args().collect();
    while i < args.len() {
        match args[i].as_str() {
            "--output" => {
                i += 1;
                output = args.get(i).map(PathBuf::from);
            }
            "--data-dir" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    data_dir = PathBuf::from(v);
                }
            }
            "--refresh" => {
                mode = Mode::Refresh;
                hidden = true;
            }
            "--hidden" => hidden = true,
            _ => {}
        }
        i += 1;
    }
    Args {
        output: output.unwrap_or_else(|| std::env::temp_dir().join("velqor-youtube-cookies.txt")),
        data_dir,
        mode,
        hidden,
    }
}

fn dirs_like_data_dir() -> PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        PathBuf::from(home).join(".local/share/velqor/webview")
    } else {
        std::env::temp_dir().join("velqor-webview")
    }
}

fn main() {
    let args = parse_args();
    let _ = fs::create_dir_all(&args.data_dir);

    let url = match args.mode {
        Mode::Login => LOGIN_URL,
        Mode::Refresh => REFRESH_URL,
    };

    let event_loop = EventLoop::new();
    let mut window_builder = WindowBuilder::new().with_title("Conectar ao YouTube Music");
    if args.hidden {
        window_builder = window_builder.with_visible(false);
    }
    let window = window_builder.build(&event_loop).unwrap();

    let mut web_context = wry::WebContext::new(Some(args.data_dir.clone()));
    let builder = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_url(url)
        .with_user_agent(
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 \
             (KHTML, like Gecko) Version/17.4.1 Safari/605.1.15",
        )
        .with_on_page_load_handler(|event, url| {
            if matches!(event, wry::PageLoadEvent::Finished)
                && url.starts_with("https://music.youtube.com")
            {
                println!("loaded:{url}");
            }
        });

    #[cfg(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "ios",
        target_os = "android"
    ))]
    let webview = builder.build(&window).unwrap();
    #[cfg(not(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "ios",
        target_os = "android"
    )))]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        let vbox = window.default_vbox().unwrap();
        builder.build_gtk(vbox).unwrap()
    };

    let output = args.output.clone();
    let mut triggered = false;
    let mut trigger_at: Option<Instant> = None;
    let mut done = false;
    let start = Instant::now();
    let timeout = Duration::from_secs(300);

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(250));

        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            *control_flow = ControlFlow::Exit;
            return;
        }

        if !done && start.elapsed() > timeout {
            done = true;
            *control_flow = ControlFlow::Exit;
            return;
        }

        let page_loaded = webview
            .url()
            .map(|u| u.starts_with("https://music.youtube.com"))
            .unwrap_or(false);
        if page_loaded && !triggered {
            triggered = true;
            trigger_at = Some(Instant::now() + Duration::from_secs(4));
        }

        if triggered && !done {
            if let Some(at) = trigger_at {
                if Instant::now() >= at {
                    let mut all_cookies = webview.cookies().unwrap_or_default();
                    for url in [
                        "https://music.youtube.com/",
                        "https://www.youtube.com/",
                        "https://accounts.google.com/",
                    ] {
                        if let Ok(extra) = webview.cookies_for_url(url) {
                            all_cookies.extend(extra);
                        }
                    }
                    let debug_path = dirs_like_data_dir().join("login-debug.txt");
                    let mut debug = format!(
                        "url={} cookies={}
",
                        webview.url().unwrap_or_default(),
                        all_cookies.len()
                    );
                    for c in &all_cookies {
                        debug.push_str(&format!(
                            "  cookie: {} domain={:?}
",
                            c.name(),
                            c.domain()
                        ));
                    }
                    let _ = fs::write(&debug_path, debug);
                    // Only youtube.com cookies are sent to YouTube Music. Sort so the most
                    // specific domain wins a name collision, exactly like a browser would.
                    all_cookies.sort_by_key(|c| c.domain().unwrap_or_default().len());
                    let mut jar = std::collections::BTreeMap::new();
                    let mut has_auth = false;
                    for cookie in all_cookies {
                        let domain = cookie.domain().unwrap_or_default();
                        if domain != "youtube.com" && !domain.ends_with(".youtube.com") {
                            continue;
                        }
                        let name = cookie.name().to_string();
                        if name.is_empty() {
                            continue;
                        }
                        if matches!(
                            name.as_str(),
                            "SID"
                                | "HSID"
                                | "SSID"
                                | "SAPISID"
                                | "__Secure-3PSID"
                                | "PSID"
                                | "SIDCC"
                        ) {
                            has_auth = true;
                        }
                        jar.insert(name, cookie.value().to_string());
                    }
                    let pairs: Vec<String> =
                        jar.into_iter().map(|(k, v)| format!("{k}={v}")).collect();
                    if has_auth && !pairs.is_empty() {
                        let _ = fs::write(&output, pairs.join("; "));
                        done = true;
                        *control_flow = ControlFlow::Exit;
                        return;
                    }
                    trigger_at = Some(Instant::now() + Duration::from_millis(500));
                }
            }
        }
    });
}
