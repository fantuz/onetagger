#![windows_subsystem = "windows"]

#[macro_use] extern crate log;

use anyhow::Error;
use clap::Parser;
use std::path::PathBuf;
use onetagger_shared::Settings;
use wry::{DragDropEvent, WebContext, WebViewBuilder};
use tao::dpi::{LogicalSize, Size};
use tao::event::{StartCause, Event, WindowEvent};
use tao::event_loop::{EventLoopBuilder, ControlFlow};
use tao::window::{WindowBuilder, Icon, Theme};

use onetagger_shared::{VERSION, COMMIT};
use onetagger_ui::StartContext;

#[cfg(target_os = "linux")]
mod linux_webview;

fn main() -> Result<(), Error> {
    // Setup 1T
    onetagger_shared::setup();
    let cli = Cli::parse();

    info!("\n\nStarting OneTagger v{VERSION} Commit: {COMMIT} OS: {}\n\n", std::env::consts::OS);
    
    #[cfg(target_os = "macos")]
    if !cli.server {
        match offer_macos_browser_restart() {
            Ok(true) => return Ok(()),
            Ok(false) => {}
            Err(error) => warn!("Continuing with the desktop window: {error}"),
        }
    }
            
    // Start
    let context = StartContext::new(cli.server, cli.path, cli.expose, cli.browser);
    let launch_url = context.session.launch_url();

    let serve = onetagger_ui::prepare_server(context)?;
    if cli.server { return serve(); }

    std::thread::spawn(move || {
        if let Err(error) = serve() { error!("Local server stopped: {error}"); }
    });
    start_webview(&launch_url, cli.webdriver, #[cfg(target_os = "linux")] cli.software_rendering)
}

#[derive(Parser, Debug, Clone)]
#[clap(version)]
struct Cli {
    /// Start in server mode (no webview window)
    #[clap(short = 'S', long)]
    server: bool,

    /// Make the server listen on `0.0.0.0`
    #[clap(long)]
    expose: bool,

    /// Path to music files
    #[clap(short, long)]
    path: Option<String>,

    /// Open in browser
    #[clap(long)]
    browser: bool,

    /// Use software rendering in the Linux desktop window from startup
    #[cfg(target_os = "linux")]
    #[clap(long)]
    software_rendering: bool,

    /// Allow local WebKitWebDriver control for native Linux regression tests.
    #[clap(long, hide = true)]
    webdriver: bool,
}

#[cfg(target_os = "macos")]
const BROWSER_COMMAND_SCRIPT: &str = r#"on browserCommand(executablePath)
    return (quoted form of executablePath) & " --server --browser"
end browserCommand"#;

/// Return true when Terminal accepts the requested browser-mode restart.
#[cfg(target_os = "macos")]
fn offer_macos_browser_restart() -> Result<bool, Error> {
    use std::process::Command;
    use native_dialog::DialogBuilder;

    // Get version
    let output = Command::new("sw_vers")
        .arg("-productVersion")
        .output()?
        .stdout;
    let version = String::from_utf8(output)?;
    // Show warning
    if version.starts_with("10.") && !version.contains("10.15") {
        let server_version = DialogBuilder::message()
            .set_title("Unsupported version")
            .set_text("In order to use One Tagger on older macOS, install a more recent browser like Google Chrome and set it as default browser. Click Yes to restart One Tagger into server mode and open in browser, No to open normally.")
            .confirm()
            .show()?;

        if server_version {
            let output = Command::new("/usr/bin/osascript")
                .args(["-e", BROWSER_COMMAND_SCRIPT, "-e", r#"on run argv
                    set launchCommand to browserCommand(item 1 of argv)
                    tell application id "com.apple.Terminal" to do script launchCommand
                end run"#])
                .arg(std::env::current_exe()?)
                .output()?;
            anyhow::ensure!(
                output.status.success(),
                "Terminal restart failed ({}): {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim(),
            );
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(all(test, target_os = "macos"))]
#[test]
fn browser_restart_quotes_the_relocated_app_path() {
    let path = "/Volumes/Music Library/OneTagger.app/Contents/MacOS/onetagger";
    let output = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", BROWSER_COMMAND_SCRIPT, "-e", "on run argv
            return browserCommand(item 1 of argv)
        end run", path])
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(String::from_utf8(output.stdout).unwrap().trim_end(),
               format!("'{path}' --server --browser"));
}

/// Start webview window
pub fn start_webview(launch_url: &str, webdriver: bool, #[cfg(target_os = "linux")] software_rendering: bool) -> Result<(), Error> {
    // Setup wry
    let event_loop = EventLoopBuilder::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let window = WindowBuilder::new()
        .with_title("One Tagger")
        .with_min_inner_size(Size::Logical(LogicalSize::new(1200.0, 550.0)))
        .with_inner_size(Size::Logical(LogicalSize::new(1280.0, 720.0)))
        .with_resizable(true)
        .with_window_icon(Some(Icon::from_rgba(include_bytes!("../../../assets/64x64.bin").to_vec(), 64, 64).unwrap()))
        .with_theme(Some(Theme::Dark))
        .build(&event_loop)?;
    window.set_inner_size(Size::Logical(LogicalSize::new(1280.0, 720.0)));
    let mut context = WebContext::new(Some(Settings::get_folder()?.join("webview")));
    // Opt-in only: normal application sessions never enable automation.
    context.set_allows_automation(webdriver);
    let p = proxy.clone();

    // Register menu for MacOS shortcuts to work
    #[cfg(target_os = "macos")]
    let _menu = {
        use muda::{Menu, Submenu, PredefinedMenuItem};
        let menu = Menu::new();

        let submenu = Submenu::new("Edit", true);
        submenu.append_items(&[
            &PredefinedMenuItem::undo(None),
            &PredefinedMenuItem::redo(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::cut(None),
            &PredefinedMenuItem::copy(None),
            &PredefinedMenuItem::paste(None),
            &PredefinedMenuItem::select_all(None),
        ])?;

        menu.append(&submenu)?;
        menu.init_for_nsapp();
	    debug!("Added menu");

        menu
    };
    
    // Configure
    let mut webview = WebViewBuilder::new_with_web_context(&mut context)
        .with_devtools(Settings::load().map(|s| s.devtools()).unwrap_or(false))
        .with_ipc_handler(move |message| {
            let proxy = &p;
            if message.body() == "devtools" {
                proxy.send_event(CustomWindowEvent::DevTools).ok();
            }
            if message.body() == "exit" {
                proxy.send_event(CustomWindowEvent::Exit).ok();
            }
        });

    #[cfg(not(target_os = "linux"))]
    { webview = webview.with_url(launch_url); }

    // Windows webview2 does NOT support custom DnD, janky workaround
    if cfg!(target_os = "windows") {
        // Handler
        let proxy = proxy.clone();
        let handle_url = move |url: String| -> bool {
            debug!("WebView navigation requested");
            if url.starts_with("file://") {
                let url = url.replace("file:///", "");
                let path = urlencoding::decode(&url).map(|r| r.to_string()).unwrap_or(url).replace("/", "\\");
                proxy.send_event(CustomWindowEvent::DropFolder(path.into())).ok();
                return false;
            }
            true
        };
        
        // Register
        webview = webview.with_navigation_handler(handle_url.clone());
        webview = webview.with_new_window_req_handler(move |url, _features| {
            if handle_url(url) {
                wry::NewWindowResponse::Allow
            } else {
                wry::NewWindowResponse::Deny
            }
        });
    }

    // Handle dropped folders (for all other than Windows)
    if cfg!(not(target_os = "windows")) {
        webview = webview.with_drag_drop_handler(move |event| {
            match event {
                DragDropEvent::Drop { mut paths, .. } => {
                    if paths.len() > 1 || paths.is_empty() {
                        warn!("Drop only 1 path!");
                        return true;
                    }
                    let path = paths.remove(0);
                    if path.is_dir() {
                        proxy.send_event(CustomWindowEvent::DropFolder(path)).ok();
                        return true;
                    }
                    if path.is_file() {
                        return false;
                    }
                },
                _ => {}
            }

            true
        });
    }

    // Non-linux Webview
    #[cfg(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "ios",
        target_os = "android",
    ))]
    let webview = webview.build(&window)?;

    #[cfg(not(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "ios",
        target_os = "android"
    )))]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        let vbox = window.default_vbox().ok_or_else(|| anyhow::anyhow!("GTK window has no content area"))?;
        let view = webview.build_gtk(vbox)?;
        #[cfg(target_os = "linux")]
        linux_webview::load(&view, vbox, launch_url, software_rendering);
        view
    };

    // Event loop
    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::NewEvents(StartCause::Init) => {
                debug!("Started webview!");
            },
            // Check for unsaved progress
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                #[cfg(target_os = "linux")]
                if !linux_webview::page_visible(&webview) {
                    *control_flow = ControlFlow::Exit;
                    return;
                }
                match webview.evaluate_script("window.onWebviewEvent ? window.onWebviewEvent({action:'exit'}) : window.ipc.postMessage('exit')") {
                    Ok(_) => {},
                    Err(e) => {
                        warn!("Failed to ask for exit: {e}");
                        *control_flow = ControlFlow::Exit;
                    }
                }

            },
            // Drop folder to client
            Event::UserEvent(CustomWindowEvent::DropFolder(path)) => {
                match webview.evaluate_script(&format!("window.onWebviewEvent({{\"action\": \"browse\", \"path\": \"{}\"}})", path.to_string_lossy().replace("\\", "\\\\").replace("\"", "\\\""))) {
                    Ok(_) => {},
                    Err(e) => error!("Failed executing JS on webview: {e}"),
                }
            },
            // Open devtools
            Event::UserEvent(CustomWindowEvent::DevTools) => {
                webview.open_devtools();
            },
            // Exit from UI
            Event::UserEvent(CustomWindowEvent::Exit) => {
                debug!("Exitting webview loop...");
                *control_flow = ControlFlow::Exit;
            }
            _ => ()
        }

    });

}

enum CustomWindowEvent {
    DropFolder(PathBuf),
    DevTools,
    Exit
}

