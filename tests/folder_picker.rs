use laravel::process;
use laravel::testing::prelude::*;

#[cfg(target_os = "linux")]
#[laravel::test]
async fn choosing_a_folder_returns_the_path_the_dialog_gave_back(app: Application) {
    let processes = process::fake().with("zenity *", "/home/reviewer/project\n");

    app.post("/folder-picker")
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json(json!({ "path": "/home/reviewer/project" }));

    processes.assert_ran("zenity --file-selection --directory '--title=Escolher repositório'");
}

#[cfg(target_os = "linux")]
#[laravel::test]
async fn the_dialog_starts_at_the_folder_already_typed(app: Application) {
    let folder = tempfile::tempdir().unwrap();
    let start = folder.path().display().to_string();
    let processes = process::fake().with("zenity *", "");

    app.post("/folder-picker")
        .header("accept", "application/json")
        .form([("path", start.as_str())])
        .await
        .assert_ok();

    processes.assert_ran_where(|process| {
        process
            .arguments()
            .iter()
            .any(|argument| *argument == *format!("--filename={start}/"))
    });
}

#[cfg(target_os = "linux")]
#[laravel::test]
async fn closing_the_dialog_chooses_nothing(app: Application) {
    let _processes = process::fake().with("zenity *", process::result().exit_code(1));

    app.post("/folder-picker")
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json(json!({ "path": null }));
}

#[cfg(target_os = "linux")]
#[laravel::test]
async fn kdialog_is_used_when_zenity_is_not_installed(app: Application) {
    let processes = process::fake()
        .with(
            "zenity *",
            process::result().failed_to_start(std::io::ErrorKind::NotFound),
        )
        .with("kdialog *", "/home/reviewer/project\n");

    app.post("/folder-picker")
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json(json!({ "path": "/home/reviewer/project" }));

    processes.assert_ran_where(|process| process.program() == "kdialog");
}

#[cfg(target_os = "linux")]
#[laravel::test]
async fn without_any_dialog_installed_the_reviewer_is_told_to_type_the_path(app: Application) {
    let _processes = process::fake()
        .with(
            "zenity *",
            process::result().failed_to_start(std::io::ErrorKind::NotFound),
        )
        .with(
            "kdialog *",
            process::result().failed_to_start(std::io::ErrorKind::NotFound),
        );

    app.post("/folder-picker")
        .header("accept", "application/json")
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("path", "Nenhum seletor de pastas")]);
}

#[cfg(any(windows, target_os = "macos"))]
const DIALOG: &str = if cfg!(windows) { "powershell" } else { "osascript" };

#[cfg(any(windows, target_os = "macos"))]
#[laravel::test]
async fn the_systems_own_dialog_returns_the_chosen_folder(app: Application) {
    let processes = process::fake().with(&format!("{DIALOG} *"), "/Users/reviewer/project\n");

    app.post("/folder-picker")
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json(json!({ "path": "/Users/reviewer/project" }));

    processes.assert_ran_where(|process| process.program() == DIALOG);
}

#[cfg(any(windows, target_os = "macos"))]
#[laravel::test]
async fn closing_the_systems_own_dialog_chooses_nothing(app: Application) {
    let _processes = process::fake().with(&format!("{DIALOG} *"), process::result().exit_code(1));

    app.post("/folder-picker")
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json(json!({ "path": null }));
}
