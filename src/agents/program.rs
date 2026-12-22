use std::env;
use std::path::Path;

/// The program as the system can start it. Windows only completes a name with `.exe`, but npm installs Claude Code as a
/// `.cmd`, so the file is looked up in `PATH` here. Anything not found is returned as it came.
pub fn runnable(program: &str) -> String {
    if !cfg!(windows) || Path::new(program).extension().is_some() {
        return program.to_owned();
    }

    let folders = env::var_os("PATH").unwrap_or_default();

    // An absolute path replaces the folder it is joined to, so it is completed the same way...
    env::split_paths(&folders)
        .flat_map(|folder| ["exe", "cmd"].map(|extension| folder.join(program).with_extension(extension)))
        .find(|file| file.is_file())
        .map_or_else(|| program.to_owned(), |file| file.display().to_string())
}
