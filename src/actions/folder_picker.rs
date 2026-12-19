use std::io;
use std::path::Path;

use laravel::process::Process;
use laravel::validation::invalid;

/// The native folder dialogs the panel can open, in the order they are tried.
const DIALOGS: [fn(&str) -> Vec<String>; 2] = [zenity, kdialog];

/// Opens the system's folder dialog, starting at `start` when it is a folder, and returns the folder the reviewer
/// chose, or `None` when the dialog was cancelled. The panel runs on the reviewer's own machine, so the dialog
/// opens on their screen; a browser could not hand back an absolute path.
pub async fn choose(start: &str) -> laravel::Result<Option<String>> {
    let start = if Path::new(start).is_dir() {
        format!("{}/", start.trim_end_matches('/'))
    } else {
        String::new()
    };

    for dialog in DIALOGS {
        let arguments = dialog(&start);

        match Process::new(arguments).forever().run().await {
            Ok(result) if result.successful() => {
                let chosen = result.output().trim().to_owned();

                return Ok((!chosen.is_empty()).then_some(chosen));
            }
            // Both dialogs exit with a non-zero code when the reviewer closes them without choosing.
            Ok(_) => return Ok(None),
            Err(error) if is_not_installed(&error) => continue,
            Err(error) => return Err(error),
        }
    }

    invalid!(path => "Nenhum seletor de pastas foi encontrado. Instale o zenity ou o kdialog, ou digite o caminho.");
}

fn is_not_installed(error: &laravel::Error) -> bool {
    error
        .downcast_ref::<io::Error>()
        .is_some_and(|error| error.kind() == io::ErrorKind::NotFound)
}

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
