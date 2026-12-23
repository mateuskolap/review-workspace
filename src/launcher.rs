//! Starts the downloaded panel: prepares its data folder, updates the database, and runs the server and the queue worker
//! together until Ctrl+C. It sits next to the folders of the package, and the panel itself is in `bin/`.
//!
//! It may be started by a double click, without a terminal, so it opens the browser and shows its errors in a window.
//! The desktop app starts it too, with `--attached`, and shows the panel in a window of its own.

use std::env;
#[cfg(unix)]
use std::ffi::OsStr;
use std::ffi::OsString;
use std::fs::{self, File, TryLockError};
use std::io::{self, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ExitCode, ExitStatus, Stdio};
use std::time::Duration;

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, Signal, System};
use tokio::net::TcpStream;
use tokio::process::{Child, Command};
use tokio::sync::oneshot;
use tokio::time::{sleep, timeout};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// How long the server may take to open its port before the launcher stops waiting for it.
const START_ATTEMPTS: u32 = 300;

/// How long the server and the worker may take to write down what was interrupted, once the AI was stopped.
const STOP_LIMIT: Duration = Duration::from_secs(5);

/// How long the reviewer's shell may take to say its `PATH`.
#[cfg(unix)]
const SHELL_LIMIT: Duration = Duration::from_secs(5);

/// What comes before an error in the output of an attached launcher, for the program that started it to show.
const FAILURE: &str = "Falha: ";

type Result<T> = std::result::Result<T, String>;

/// Who is looking at the panel.
#[derive(Clone, Copy, PartialEq)]
enum View {
    /// The launcher opens the browser.
    Browser,
    /// Whoever wants to opens the address.
    None,
    /// The program that started the launcher, which holds its input open for as long as it wants the panel.
    Attached,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match start().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) if env::args().nth(1).as_deref() == Some("--attached") => {
            // In one line, for that program to tell it from the rest. It may be gone, and then nobody reads it...
            let _ = writeln!(io::stdout(), "{FAILURE}{}", message.replace("\n\n", " "));
            ExitCode::FAILURE
        }
        Err(message) => {
            eprintln!("{message}");
            show(&message).await;
            ExitCode::FAILURE
        }
    }
}

async fn start() -> Result<()> {
    let port = env::var("REVIEW_WORKSPACE_PORT").unwrap_or_else(|_| "8000".to_owned());
    let port: u16 = port.parse().map_err(|_| format!("Porta inválida: {port}"))?;
    let data = data_folder()?;

    match env::args().nth(1).as_deref() {
        None => run(port, &data, View::Browser).await,
        Some("--no-browser") => run(port, &data, View::None).await,
        Some("--attached") => run(port, &data, View::Attached).await,
        Some("-h" | "--help") => {
            print_help(port, &data);
            Ok(())
        }
        Some("-V" | "--version") => {
            println!("review-workspace {VERSION}");
            Ok(())
        }
        Some(option) => Err(format!("Opção desconhecida: {option}. Use --help.")),
    }
}

fn print_help(port: u16, data: &Path) {
    println!(
        "Uso: review-workspace [--no-browser | --attached]

Inicia o painel em http://127.0.0.1:{port} e o abre no navegador. Ctrl+C encerra.

Opções:
  --no-browser            Não abre o navegador
  --attached              Para outro programa iniciar o painel: não abre o navegador e, quando a
                          entrada padrão se fecha, encerra tudo na hora, inclusive a IA

Variáveis de ambiente:
  REVIEW_WORKSPACE_PORT   Porta do painel (padrão: 8000)
  REVIEW_WORKSPACE_DATA   Pasta do banco e das configurações
                          (em uso: {})
  CLAUDE_BINARY           Caminho do Claude Code (padrão: o claude do PATH)",
        data.display()
    );
}

async fn run(port: u16, data: &Path, view: View) -> Result<()> {
    let mut stop = StopRequests::listen(view).map_err(|error| format!("Não foi possível ouvir o Ctrl+C: {error}"))?;
    let mut panel = Panel::installed(port, data)?;
    let Some(_lock) = lock(data)? else {
        return show_running(port, data, view).await;
    };

    fs::write(port_file(data), port.to_string())
        .map_err(|error| format!("Não foi possível usar a pasta {}: {error}", data.display()))?;
    panel.write_settings().await?;
    panel.migrate().await?;
    panel.find_agent().await;

    let mut server = panel.spawn(&["serve", "--host", "127.0.0.1", "--port", &port.to_string(), "--quiet"])?;
    let mut worker = panel.spawn(&["queue:work", "--concurrency=4", "--quiet"])?;

    let ended = tokio::select! {
        status = server.wait() => Some(status),
        status = worker.wait() => Some(status),
        () = stop.next() => None,
        () = announce(port, data, view) => unreachable!("the announcement never ends"),
    };

    if view == View::Attached {
        stop_now(&mut server, &mut worker).await;
    } else {
        if ended.is_none() {
            println!("\nEncerrando. Se a IA estiver trabalhando, espera ela terminar; Ctrl+C de novo encerra já.");
        }

        // Windows has no way to ask the other one to stop when one of them ended...
        if ended.is_none() || cfg!(unix) {
            terminate(&server);
            terminate(&worker);

            tokio::select! {
                // Each one finishes what it is doing, such as an answer of the AI...
                _ = async { tokio::join!(server.wait(), worker.wait()) } => {}
                () = stop.next() => {}
            }
        }

        kill(&mut server, &mut worker).await;
    }

    match ended {
        Some(status) => Err(format!(
            "O servidor ou o worker parou ({}). Se a porta {port} estiver em uso, escolha outra com \
             REVIEW_WORKSPACE_PORT.",
            describe(status)
        )),
        None => Ok(()),
    }
}

/// Stops the panel without waiting for the AI, which stops first. The worker then has a moment to write down what was
/// interrupted. Killed before that, as on Windows, it does so the next time the panel runs.
async fn stop_now(server: &mut Child, worker: &mut Child) {
    let programs = started_by(&[&*server, &*worker]);

    terminate(server);
    terminate(worker);
    end(&programs, Signal::Term);

    if cfg!(unix) {
        let _ = timeout(STOP_LIMIT, async { tokio::join!(server.wait(), worker.wait()) }).await;
    }

    // Those that ignored the request, or that the worker started meanwhile...
    end(&programs, Signal::Kill);
    kill(server, worker).await;
}

/// Says where the panel is once it answers, and then waits forever.
async fn announce(port: u16, data: &Path, view: View) {
    if answers(port).await {
        // Another program may be on the port, and then the server is about to stop...
        sleep(Duration::from_millis(500)).await;
        println!("review-workspace {VERSION} em {} (Ctrl+C encerra)", url(port));
        println!("Dados em {}", data.display());

        if view == View::Browser {
            open_browser(&url(port));
        }
    }

    std::future::pending().await
}

/// Takes the reviewer to the panel that is already using the data folder, which may be on another port.
async fn show_running(port: u16, data: &Path, view: View) -> Result<()> {
    let port = fs::read_to_string(port_file(data))
        .ok()
        .and_then(|port| port.parse().ok())
        .unwrap_or(port);

    if !answers(port).await {
        return Err(format!(
            "O painel já está rodando com os dados em {}, mas não responde em {}. Ele pode estar encerrando: tente de \
             novo em instantes.",
            data.display(),
            url(port)
        ));
    }

    println!("O painel já está rodando em {}", url(port));

    if view == View::Browser {
        open_browser(&url(port));
    }

    Ok(())
}

/// Waits for the server to open its port.
async fn answers(port: u16) -> bool {
    for _ in 0..START_ATTEMPTS {
        if TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
            return true;
        }

        sleep(Duration::from_millis(100)).await;
    }

    false
}

fn url(port: u16) -> String {
    format!("http://127.0.0.1:{port}")
}

/// Where the running panel leaves its port. The lock file can't hold it: Windows keeps others from reading that one.
fn port_file(data: &Path) -> PathBuf {
    data.join(".port")
}

fn describe(status: io::Result<ExitStatus>) -> String {
    match status {
        Ok(status) => status.to_string(),
        Err(error) => error.to_string(),
    }
}

/// The panel's program with the settings it runs with.
struct Panel<'a> {
    program: PathBuf,
    /// The package's folder, with `public/` and `resources/`.
    package: PathBuf,
    data: &'a Path,
    port: u16,
    /// Where to look for programs, when it is not what the launcher was given.
    path: Option<OsString>,
}

impl<'a> Panel<'a> {
    fn installed(port: u16, data: &'a Path) -> Result<Self> {
        // The launcher may have been called by a link, from another folder...
        let launcher = env::current_exe()
            .and_then(dunce::canonicalize)
            .map_err(|error| format!("Não foi possível achar a pasta do painel: {error}"))?;
        let package = launcher.parent().unwrap_or(Path::new(".")).to_owned();
        let program = package
            .join("bin")
            .join(format!("review-workspace{}", env::consts::EXE_SUFFIX));

        if !program.is_file() {
            return Err(format!(
                "Falta o arquivo {}.\n\nO programa não funciona sozinho nem de dentro do arquivo compactado. Extraia o \
                 pacote inteiro e abra o review-workspace da pasta extraída, sem tirá-lo de lá.",
                program.display()
            ));
        }

        Ok(Self {
            program,
            package,
            data,
            port,
            path: None,
        })
    }

    fn settings_file(&self) -> PathBuf {
        self.data.join(".env")
    }

    /// Writes the settings of the first run, with a key of its own.
    async fn write_settings(&self) -> Result<()> {
        let file = self.settings_file();

        if file.exists() {
            return Ok(());
        }

        let output = Command::new(&self.program)
            .args(["key:generate", "--show"])
            .current_dir(self.data)
            .env_remove("APP_KEY")
            .output()
            .await
            .map_err(|error| format!("Não foi possível iniciar o painel: {error}"))?;
        let key = String::from_utf8_lossy(&output.stdout).trim().to_owned();

        if !output.status.success() || !key.starts_with("base64:") {
            return Err("Não foi possível gerar a chave do painel.".to_owned());
        }

        let draft = self.data.join(".env.new");

        fs::write(&draft, settings(&key))
            .and_then(|()| only_for_the_owner(&draft, 0o600))
            .and_then(|()| fs::rename(&draft, &file))
            .map_err(|error| format!("Não foi possível gravar {}: {error}", file.display()))
    }

    async fn migrate(&self) -> Result<()> {
        let status = self
            .command()
            .args(["migrate", "--force", "--quiet"])
            .status()
            .await
            .map_err(|error| format!("Não foi possível iniciar o painel: {error}"))?;

        if status.success() {
            Ok(())
        } else {
            Err("Não foi possível atualizar o banco de dados.".to_owned())
        }
    }

    /// Started from an icon, the launcher does not get the `PATH` that the reviewer's terminal sets up, and the agent
    /// is usually only there.
    async fn find_agent(&mut self) {
        #[cfg(unix)]
        if env::var_os("CLAUDE_BINARY").is_none() && !finds("claude", env::var_os("PATH").as_deref()) {
            self.path = shell_path().await.filter(|path| finds("claude", Some(path)));
        }
    }

    fn spawn(&self, arguments: &[&str]) -> Result<Child> {
        let mut command = self.command();
        // Only the launcher hears the terminal's Ctrl+C, and passes it on once...
        #[cfg(unix)]
        command.process_group(0);

        command
            .args(arguments)
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| format!("Não foi possível iniciar o painel: {error}"))
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);

        // A variable exported in the terminal would win over `.env`, and the panel could open another project's
        // database...
        for name in settings("").lines().filter_map(|line| line.split_once('=')) {
            command.env_remove(name.0);
        }

        command
            .current_dir(self.data)
            .stdin(Stdio::null())
            .env("APP_BASE_PATH", &self.package)
            .env("APP_URL", format!("http://127.0.0.1:{}", self.port))
            .env("DATABASE_URL", database_url(self.data));

        if let Some(path) = &self.path {
            command.env("PATH", path);
        }

        command
    }
}

#[cfg(unix)]
fn finds(program: &str, path: Option<&OsStr>) -> bool {
    path.is_some_and(|path| env::split_paths(path).any(|folder| folder.join(program).is_file()))
}

/// The `PATH` of a terminal of the reviewer, as their shell's own files set it up, with the folders where the agent is
/// installed by default.
#[cfg(unix)]
async fn shell_path() -> Option<OsString> {
    const MARK: &str = "review-workspace-path=";

    let shell = env::var_os("SHELL").unwrap_or_else(|| "/bin/sh".into());
    let output = Command::new(shell)
        .args(["-l", "-i", "-c", &format!("printf '\\n{MARK}%s\\n' \"$PATH\"")])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        // An interactive shell would take the terminal from the launcher...
        .process_group(0)
        .kill_on_drop(true)
        .output();
    let output = timeout(SHELL_LIMIT, output).await.ok().and_then(io::Result::ok);
    let said = output.map(|output| String::from_utf8_lossy(&output.stdout).into_owned());
    // What the files print on their own comes before...
    let path = said
        .as_deref()
        .and_then(|said| said.lines().rev().find_map(|line| line.strip_prefix(MARK)))
        .map_or_else(|| env::var_os("PATH").unwrap_or_default(), OsString::from);
    let usual = env::home_dir().map(|home| home.join(".local/bin"));
    let usual = usual
        .into_iter()
        .chain(["/opt/homebrew/bin".into(), "/usr/local/bin".into()]);

    env::join_paths(env::split_paths(&path).chain(usual)).ok()
}

fn settings(key: &str) -> String {
    format!(
        r#"APP_NAME=review-workspace
APP_ENV=production
APP_KEY={key}
APP_DEBUG=false
APP_URL=http://127.0.0.1:8000
LOG_CHANNEL=stderr
LOG_LEVEL=warn
DB_CONNECTION=sqlite
DATABASE_URL="sqlite://storage/app/database.sqlite?mode=rwc&journal_mode=wal&synchronous=normal"
SESSION_DRIVER=database
CACHE_STORE=database
QUEUE_CONNECTION=database
BROADCAST_CONNECTION=log
AGENT_MAX_CONCURRENT_RUNS=2
AGENT_RUN_TIMEOUT=15
AGENT_BATCH_TIMEOUT=60
"#
    )
}

/// The database in the data folder. The path is part of a URL, so what has a meaning there is encoded.
fn database_url(data: &Path) -> String {
    let file = data.join("storage").join("app").join("database.sqlite");
    let path: String = file
        .to_string_lossy()
        .chars()
        .map(|char| match char {
            '%' => "%25".to_owned(),
            '?' => "%3F".to_owned(),
            '#' => "%23".to_owned(),
            char => char.to_string(),
        })
        .collect();

    format!("sqlite://{path}?mode=rwc&journal_mode=wal&synchronous=normal")
}

/// Where each system keeps a program's data, unless the reviewer chose a folder.
fn data_folder() -> Result<PathBuf> {
    let folder = |name: &str| env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    let home = || env::home_dir().ok_or("Não foi possível achar a pasta do usuário. Defina REVIEW_WORKSPACE_DATA.");

    let data = if let Some(data) = folder("REVIEW_WORKSPACE_DATA") {
        data
    } else if cfg!(windows) {
        folder("LOCALAPPDATA")
            .map_or_else(|| Ok::<_, &str>(home()?.join("AppData").join("Local")), Ok)?
            .join("review-workspace")
    } else if cfg!(target_os = "macos") {
        home()?.join("Library/Application Support/review-workspace")
    } else {
        folder("XDG_DATA_HOME")
            .map_or_else(|| Ok::<_, &str>(home()?.join(".local/share")), Ok)?
            .join("review-workspace")
    };

    std::path::absolute(&data).map_err(|error| format!("Pasta inválida {}: {error}", data.display()))
}

/// Creates the data folder and keeps a second panel from using it. `None` when a panel already does.
fn lock(data: &Path) -> Result<Option<File>> {
    let prepare = || {
        let is_new = !data.exists();
        fs::create_dir_all(data.join("storage").join("app"))?;

        if is_new {
            only_for_the_owner(data, 0o700)?;
        }

        File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(data.join(".lock"))
    };
    let file = prepare().map_err(|error| format!("Não foi possível usar a pasta {}: {error}", data.display()))?;

    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(format!("Não foi possível usar a pasta {}: {error}", data.display())),
    }
}

/// The data folder holds code and conversations. On Windows the user's folder is already private.
#[cfg(unix)]
fn only_for_the_owner(path: &Path, mode: u32) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    fs::set_permissions(path, fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn only_for_the_owner(_: &Path, _: u32) -> io::Result<()> {
    Ok(())
}

/// Ctrl+C and, where they exist, the signals that ask a program to stop. Of an attached launcher, also the end of its
/// input, which comes even when the program that started it crashes.
struct StopRequests {
    detached: Option<oneshot::Receiver<()>>,
    #[cfg(unix)]
    signals: [tokio::signal::unix::Signal; 3],
    #[cfg(windows)]
    ctrl_c: tokio::signal::windows::CtrlC,
}

impl StopRequests {
    #[cfg(unix)]
    fn listen(view: View) -> io::Result<Self> {
        use tokio::signal::unix::{SignalKind, signal};

        Ok(Self {
            detached: end_of_input(view),
            signals: [
                signal(SignalKind::interrupt())?,
                signal(SignalKind::terminate())?,
                signal(SignalKind::hangup())?,
            ],
        })
    }

    #[cfg(windows)]
    fn listen(view: View) -> io::Result<Self> {
        Ok(Self {
            detached: end_of_input(view),
            ctrl_c: tokio::signal::windows::ctrl_c()?,
        })
    }

    async fn next(&mut self) {
        let detached = async {
            match &mut self.detached {
                Some(detached) => _ = detached.await,
                None => std::future::pending().await,
            }
        };
        #[cfg(unix)]
        let asked = async {
            let [interrupt, terminate, hangup] = &mut self.signals;

            tokio::select! {
                _ = interrupt.recv() => {}
                _ = terminate.recv() => {}
                _ = hangup.recv() => {}
            }
        };
        #[cfg(windows)]
        let asked = async { _ = self.ctrl_c.recv().await };

        tokio::select! {
            () = detached => {}
            () = asked => {}
        }
    }
}

/// Resolves when whoever started an attached launcher closes its input. It is read in a thread of its own, as one of
/// the runtime's would keep the launcher from ending until something came.
fn end_of_input(view: View) -> Option<oneshot::Receiver<()>> {
    if view != View::Attached {
        return None;
    }

    let (ended, end) = oneshot::channel();

    std::thread::spawn(move || {
        let _ = io::stdin().read_to_end(&mut Vec::new());
        let _ = ended.send(());
    });

    Some(end)
}

#[cfg(unix)]
fn terminate(child: &Child) {
    if let Some(id) = child.id().and_then(|id| i32::try_from(id).ok()) {
        // SAFETY: `kill` takes plain integers, and the id is of a child that was not reaped yet...
        unsafe {
            libc::kill(id, libc::SIGTERM);
        }
    }
}

/// Windows sends Ctrl+C to every program in the window, so they are stopping already.
#[cfg(not(unix))]
fn terminate(_: &Child) {}

/// Ends the panel and whatever it is running, such as the agent, which would go on without it.
async fn kill(server: &mut Child, worker: &mut Child) {
    let programs = started_by(&[&*server, &*worker]);

    // Fails only for one that has already ended...
    let _ = tokio::join!(server.kill(), worker.kill());
    end(&programs, Signal::Kill);
}

/// The programs running under these ones, at any depth.
fn started_by(children: &[&Child]) -> Vec<Pid> {
    let Some(system) = processes() else {
        return Vec::new();
    };
    let mut found: Vec<Pid> = children
        .iter()
        .filter_map(|child| child.id())
        .map(Pid::from_u32)
        .collect();
    let roots = found.len();
    let mut index = 0;

    while let Some(&parent) = found.get(index) {
        let started = system
            .processes()
            .iter()
            .filter(|(_, process)| process.parent() == Some(parent));
        found.extend(
            started
                .map(|(id, _)| *id)
                .filter(|id| !found.contains(id))
                .collect::<Vec<_>>(),
        );
        index += 1;
    }

    found.split_off(roots)
}

/// Sends the signal to those still running. Windows only knows how to kill.
fn end(programs: &[Pid], signal: Signal) {
    let Some(system) = processes().filter(|_| !programs.is_empty()) else {
        return;
    };

    for process in programs.iter().filter_map(|id| system.process(*id)) {
        if process.kill_with(signal).is_none() {
            process.kill();
        }
    }
}

/// Every program running, or `None` where the system does not say.
fn processes() -> Option<System> {
    let mut system = System::new().ok()?;
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());

    Some(system)
}

/// Opens the panel in the reviewer's browser. Its address is in the terminal too, so a failure is not an error.
fn open_browser(url: &str) {
    let arguments: &[&str] = if cfg!(windows) {
        &["rundll32", "url.dll,FileProtocolHandler", url]
    } else if cfg!(target_os = "macos") {
        &["open", url]
    } else if has_screen() {
        &["xdg-open", url]
    } else {
        // `xdg-open` would start a text browser over the launcher's own output...
        return;
    };

    let mut command = Command::new(arguments[0]);
    // Ctrl+C in the terminal must not close a browser that started here...
    #[cfg(unix)]
    command.process_group(0);

    let _ = command
        .args(&arguments[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

/// Whether a Linux session has where to open a window.
fn has_screen() -> bool {
    ["WAYLAND_DISPLAY", "DISPLAY"]
        .iter()
        .any(|name| env::var_os(name).is_some_and(|value| !value.is_empty()))
}

/// Keeps an error on the screen after a double click. Windows opens a terminal that would close before it could be
/// read, macOS leaves its terminal open, and Linux opens none.
async fn show(message: &str) {
    let in_terminal = io::stdin().is_terminal() || io::stdout().is_terminal() || io::stderr().is_terminal();

    if cfg!(windows) && io::stdin().is_terminal() {
        eprintln!("Pressione Enter para fechar.");
        let _ = io::stdin().read_line(&mut String::new());
    } else if cfg!(target_os = "linux") && !in_terminal && has_screen() {
        let title = "--title=review-workspace";
        let text = format!("--text={message}");
        let dialogs: [&[&str]; 2] = [
            &["zenity", "--error", "--no-markup", title, &text],
            &["kdialog", title, "--error", message],
        ];

        for dialog in dialogs {
            // The next one is for when this one is not installed...
            if Command::new(dialog[0]).args(&dialog[1..]).status().await.is_ok() {
                break;
            }
        }
    }
}
