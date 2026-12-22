use std::fs;

use laravel::process::Process;

/// Settings of the agent itself, which may live in the panel's `.env` and are meant for it.
const AGENT_SETTINGS: [&str; 2] = ["CLAUDE_", "ANTHROPIC_"];

/// Takes the panel's own settings out of the agent's environment. The framework exports `.env`, so the commands the
/// agent runs in the reviewed repository, such as its tests, would see the panel's `DATABASE_URL` and `APP_KEY` instead
/// of the project's.
pub fn without_panel_settings(process: Process) -> Process {
    let settings = fs::read_to_string(".env").unwrap_or_default();

    names(&settings)
        .chain(["APP_BASE_PATH"])
        .fold(process, |process, name| process.remove_env(name))
}

fn names(settings: &str) -> impl Iterator<Item = &str> {
    settings
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(name, _)| name.trim().trim_start_matches("export ").trim())
        .filter(|name| !name.is_empty() && !name.starts_with('#'))
        .filter(|name| !AGENT_SETTINGS.iter().any(|prefix| name.starts_with(prefix)))
}

#[cfg(test)]
mod tests {
    use super::names;

    #[test]
    fn only_the_panels_own_settings_are_taken_out() {
        let settings = "APP_KEY=base64:a=\n\n# DB_HOST=x\nexport DATABASE_URL=\"sqlite://a?b=c\"\nCLAUDE_CONFIG_DIR=/c\nANTHROPIC_API_KEY=k\nnothing";

        assert_eq!(names(settings).collect::<Vec<_>>(), ["APP_KEY", "DATABASE_URL"]);
    }
}
