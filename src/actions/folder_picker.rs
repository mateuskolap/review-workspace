use std::io;
use std::path::{MAIN_SEPARATOR, Path, is_separator};

use laravel::process::Process;
use laravel::validation::invalid;

/// The native folder dialogs the panel can open, in the order they are tried.
#[cfg(not(any(windows, target_os = "macos")))]
const DIALOGS: [fn(&str) -> Vec<String>; 2] = [zenity, kdialog];
#[cfg(target_os = "macos")]
const DIALOGS: [fn(&str) -> Vec<String>; 1] = [osascript];
#[cfg(windows)]
const DIALOGS: [fn(&str) -> Vec<String>; 1] = [powershell];

/// The variable that hands the starting folder to PowerShell, so the path is never read as code.
#[cfg(windows)]
const START: &str = "REVIEW_WORKSPACE_START_FOLDER";

/// Opens the system's folder dialog, starting at `start` when it is a folder, and returns the folder the reviewer
/// chose, or `None` when the dialog was cancelled. The panel runs on the reviewer's own machine, so the dialog
/// opens on their screen; a browser could not hand back an absolute path.
pub async fn choose(start: &str) -> laravel::Result<Option<String>> {
    let start = if Path::new(start).is_dir() {
        format!("{}{MAIN_SEPARATOR}", start.trim_end_matches(is_separator))
    } else {
        String::new()
    };

    for dialog in DIALOGS {
        let arguments = dialog(&start);

        let process = Process::new(arguments).forever();
        #[cfg(windows)]
        let process = process.env(START, &start);

        match process.run().await {
            Ok(result) if result.successful() => {
                let chosen = result.output().trim().to_owned();

                return Ok((!chosen.is_empty()).then_some(chosen));
            }
            // Every dialog exits with a non-zero code when the reviewer closes it without choosing.
            Ok(_) => return Ok(None),
            Err(error) if is_not_installed(&error) => continue,
            Err(error) => return Err(error),
        }
    }

    if cfg!(any(windows, target_os = "macos")) {
        invalid!(path => "O seletor de pastas do sistema não foi encontrado. Digite o caminho.");
    }

    invalid!(path => "Nenhum seletor de pastas foi encontrado. Instale o zenity ou o kdialog, ou digite o caminho.");
}

fn is_not_installed(error: &laravel::Error) -> bool {
    error
        .downcast_ref::<io::Error>()
        .is_some_and(|error| error.kind() == io::ErrorKind::NotFound)
}

#[cfg(target_os = "macos")]
fn osascript(start: &str) -> Vec<String> {
    // The folder goes as an argument, so it is never read as code...
    let script = r#"on run {startFolder}
    tell current application to activate
    if startFolder is "" then
        set chosen to choose folder with prompt "Escolher repositório"
    else
        set chosen to choose folder with prompt "Escolher repositório" default location (POSIX file startFolder)
    end if
    return POSIX path of chosen
end run"#;

    ["osascript", "-e", script, start].map(str::to_owned).to_vec()
}

#[cfg(windows)]
fn powershell(_: &str) -> Vec<String> {
    // The invisible owner keeps the dialog in front of the browser...
    let script = format!(
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
         Add-Type -AssemblyName System.Windows.Forms; \
         $dialog = New-Object System.Windows.Forms.FolderBrowserDialog; \
         $dialog.Description = 'Escolher o reposit' + [char]243 + 'rio'; \
         $dialog.ShowNewFolderButton = $false; \
         if ($env:{START}) {{ $dialog.SelectedPath = $env:{START} }}; \
         $owner = New-Object System.Windows.Forms.Form -Property @{{ TopMost = $true }}; \
         if ($dialog.ShowDialog($owner) -ne 'OK') {{ exit 1 }}; \
         [Console]::Out.Write($dialog.SelectedPath)"
    );

    ["powershell", "-NoProfile", "-STA", "-Command", &script]
        .map(str::to_owned)
        .to_vec()
}

#[cfg(not(any(windows, target_os = "macos")))]
fn zenity(start: &str) -> Vec<String> {
    let mut arguments = [
        "zenity",
        "--file-selection",
        "--directory",
        "--title=Escolher repositório",
    ]
    .map(str::to_owned)
    .to_vec();

    if !start.is_empty() {
        arguments.push(format!("--filename={start}"));
    }

    arguments
}

#[cfg(not(any(windows, target_os = "macos")))]
fn kdialog(start: &str) -> Vec<String> {
    let start = if start.is_empty() { "." } else { start };

    [
        "kdialog",
        "--title",
        "Escolher repositório",
        "--getexistingdirectory",
        start,
    ]
    .map(str::to_owned)
    .to_vec()
}
