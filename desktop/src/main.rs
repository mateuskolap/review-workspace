//! The desktop app: the panel in a window of its own. It starts the launcher of the package it carries, shows the panel
//! once it answers, and ends it, with the AI, as the window closes.
//!
//! The page is a remote one for Tauri, so it gets no access to the system beyond what a browser would give it.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::{BufRead, BufReader};
use std::net::{SocketAddr, TcpStream};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, RunEvent, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

const WINDOW: &str = "panel";

/// What the launcher puts before an error in its output.
const FAILURE: &str = "Falha: ";

/// The launcher this app started, until it ends.
struct Launcher(Mutex<Option<Child>>);

fn main() {
    let app = tauri::Builder::default()
        // Comes first, so that a second start ends before it does anything...
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_window(app)))
        .plugin(tauri_plugin_dialog::init())
        .manage(Launcher(Mutex::new(None)))
        .setup(|app| {
            let app = app.handle().clone();
            thread::spawn(move || {
                if let Err(message) = run_panel(&app) {
                    fail(&app, message);
                }
            });

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("the desktop app could not start");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            stop(app);
        }
    });
}

/// Shows the panel until it ends. The error is a message for the reviewer.
fn run_panel(app: &AppHandle) -> Result<(), String> {
    let output = start_launcher(app).map_err(|error| format!("Não foi possível iniciar o painel: {error}"))?;
    let mut output = BufReader::new(output).lines().map_while(Result::ok);

    let Some(url) = output.by_ref().find_map(|line| said(&line)).transpose()? else {
        return Err("O painel parou antes de abrir.".to_owned());
    };
    let address = url.socket_addrs(|| None).map_err(|error| error.to_string())?;

    open_window(app, url).map_err(|error| format!("Não foi possível abrir a janela: {error}"))?;

    if let Some(Err(message)) = output.find_map(|line| said(&line)) {
        return Err(message);
    }

    // The launcher only pointed to a panel that was already running, which is on its own from here...
    wait_for_end(&address);
    app.exit(0);

    Ok(())
}

/// What matters in a line of the launcher: the address of the panel, or why there is none.
fn said(line: &str) -> Option<Result<Url, String>> {
    if let Some(message) = line.strip_prefix(FAILURE) {
        return Some(Err(message.to_owned()));
    }

    line.split_whitespace()
        .find(|word| word.starts_with("http://127.0.0.1:"))
        .and_then(|url| Url::parse(url).ok())
        .map(Ok)
}

fn start_launcher(app: &AppHandle) -> Result<ChildStdout, Box<dyn std::error::Error>> {
    let package = app.path().resource_dir()?.join("panel");
    let mut command = Command::new(package.join(format!("review-workspace{}", std::env::consts::EXE_SUFFIX)));

    // The launcher is a program for the terminal, and Windows would open one for it...
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    let mut launcher = command
        .arg("--attached")
        // Held open for as long as the app runs: the launcher ends when it closes, even if the app crashes.
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let output = launcher.stdout.take().ok_or("o iniciador não tem saída")?;

    *app.state::<Launcher>().0.lock().unwrap() = Some(launcher);

    Ok(output)
}

fn open_window(app: &AppHandle, url: Url) -> tauri::Result<()> {
    let panel = url.origin();

    WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::External(url))
        .title("review-workspace")
        .inner_size(1440.0, 900.0)
        .min_inner_size(960.0, 600.0)
        .on_navigation(move |url| {
            let is_panel = url.origin() == panel;

            if !is_panel {
                open_in_browser(url);
            }

            is_panel
        })
        .on_new_window(|url, _| {
            open_in_browser(&url);

            NewWindowResponse::Deny
        })
        .build()?;

    Ok(())
}

/// Brings the window to the front, when the app is opened again.
fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Links come from what the AI writes, so only web addresses leave the window.
fn open_in_browser(url: &Url) {
    if matches!(url.scheme(), "http" | "https") {
        let _ = open::that_detached(url.as_str());
    }
}

fn wait_for_end(address: &[SocketAddr]) {
    while TcpStream::connect(address).is_ok() {
        thread::sleep(Duration::from_secs(2));
    }
}

fn fail(app: &AppHandle, message: String) {
    let handle = app.clone();

    eprintln!("{message}");
    app.dialog()
        .message(message)
        .title("review-workspace")
        .kind(MessageDialogKind::Error)
        .show(move |_| handle.exit(1));
}

/// Tells the launcher to end the panel and the AI, by closing its input, and waits for it.
fn stop(app: &AppHandle) {
    let launcher = app.state::<Launcher>().0.lock().unwrap().take();

    if let Some(mut launcher) = launcher {
        drop(launcher.stdin.take());
        let _ = launcher.wait();
    }
}
