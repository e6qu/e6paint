//! User-initiated local services, agent registrations and release notifications.
use super::client_config::Target;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::Duration,
};

pub fn release_notice(product: &str) -> Result<Option<String>, String> {
    if env::var_os("E6PAINT_NO_UPDATE_CHECK").is_some()
        || e6_release_info::metadata(product)["tag"].is_null()
    {
        return Ok(None);
    }
    let path = dirs::cache_dir()
        .ok_or("Missing cache directory")?
        .join("e6paint");
    fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    let stamp = path.join(format!("{product}-{}", e6_release_info::VERSION));
    if stamp.try_exists().map_err(|e| e.to_string())?
        && stamp
            .metadata()
            .and_then(|m| m.modified())
            .map_err(|e| e.to_string())?
            .elapsed()
            .is_ok_and(|age| age < Duration::from_secs(86400))
    {
        let text = fs::read_to_string(stamp).map_err(|e| e.to_string())?;
        if !text.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
            return Err("Invalid release cache".into());
        }
        return Ok((!text.is_empty()).then_some(text));
    }
    let version = e6_release_info::update::available(product)?;
    fs::write(stamp, version.as_deref().unwrap_or("")).map_err(|e| e.to_string())?;
    Ok(version)
}

pub(super) struct Local {
    pub target: Target,
    process: Child,
}

impl Local {
    pub fn start() -> Result<Self, String> {
        let exe = env::current_exe().map_err(|e| e.to_string())?;
        let binary = exe
            .parent()
            .ok_or("No installation directory")?
            .join("services")
            .join(format!("e6paint-server{}", env::consts::EXE_SUFFIX));
        let folder = dirs::data_local_dir()
            .ok_or("Missing local data directory")?
            .join("e6paint");
        fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let token = oauth2::CsrfToken::new_random().secret().clone();
        let port = if super::port()? == 7457 { 7458 } else { 7457 };
        let target = Target {
            name: "Local server".into(),
            origin: super::client_config::parse_origin(&format!("http://127.0.0.1:{port}"))?,
            shauth: None,
            managed_token: Some(token.clone()),
        };
        let process = Command::new(&binary)
            .arg("serve")
            .env("E6PAINT_PORT", port.to_string())
            .env("E6PAINT_API_TOKEN", token)
            .env("E6PAINT_SERVER_DB", folder.join("desktop-server.db"))
            .env_remove("E6PAINT_PUBLIC_ORIGIN")
            .current_dir(folder)
            .stdin(Stdio::null())
            .spawn()
            .map_err(|e| {
                format!(
                    "Cannot launch {}. Extract the complete desktop archive. {e}",
                    binary.display()
                )
            })?;
        Ok(Self { target, process })
    }
    pub fn exited(&mut self) -> Result<Option<std::process::ExitStatus>, String> {
        self.process.try_wait().map_err(|e| e.to_string())
    }
}
impl Drop for Local {
    fn drop(&mut self) {
        if let Err(e) = self.process.kill().and_then(|()| self.process.wait()) {
            log::warn!("Could not stop local server: {e}");
        }
    }
}

#[derive(Clone)]
pub(super) struct Agent {
    pub label: &'static str,
    pub path: PathBuf,
    kind: &'static str,
}
pub(super) fn detect() -> Vec<Agent> {
    let mut paths = Vec::new();
    if let Some(home) = dirs::home_dir() {
        for sub in [
            ".local/bin",
            ".opencode/bin",
            ".cargo/bin",
            "AppData/Roaming/npm",
        ] {
            paths.push(home.join(sub));
        }
    }
    paths.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    if let Some(value) = env::var_os("PATH") {
        paths.extend(env::split_paths(&value).filter(|p| p.is_absolute()));
    }
    [
        ("claude", "Claude Code"),
        ("codex", "Codex"),
        ("opencode", "OpenCode 2"),
        ("pi", "Pi"),
    ]
    .into_iter()
    .filter_map(|(kind, label)| {
        let suffixes: &[&str] = if cfg!(windows) {
            &[".exe", ".cmd"]
        } else {
            &[""]
        };
        let path = paths
            .iter()
            .flat_map(|p| {
                suffixes
                    .iter()
                    .map(move |suffix| p.join(format!("{kind}{suffix}")))
            })
            .find(|p| p.is_file())?;
        Some(Agent { label, path, kind })
    })
    .collect()
}

const NAME: &str = "e6paint-desktop";
fn registration(kind: &str, url: &str) -> Result<Vec<String>, String> {
    let mut args = vec!["mcp", "add"];
    match kind {
        "claude" => args.extend(["--scope", "user", "--transport", "http", NAME, url]),
        "opencode" => args.extend(["--global", NAME, "--url", url]),
        "pi" | "codex" => args.extend([NAME, "--url", url]),
        _ => return Err("Unknown agent".into()),
    }
    Ok(args.into_iter().map(str::to_owned).collect())
}

fn check_name(path: &Path) -> Result<(), String> {
    match fs::read_to_string(path) {
        Ok(data) if data.contains(NAME) => Err(format!(
            "{NAME} already appears in {}. Review it in your agent before reinstalling.",
            path.display()
        )),
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

impl Agent {
    pub fn install(self) -> Result<String, String> {
        let home = dirs::home_dir().ok_or("Missing home directory")?;
        let config = |key: &str, sub: &str| {
            env::var_os(key)
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(sub))
        };
        match self.kind {
            "codex" => check_name(&config("CODEX_HOME", ".codex").join("config.toml"))?,
            "claude" => check_name(&config("CLAUDE_CONFIG_DIR", "").join(".claude.json"))?,
            "pi" => check_name(&config("PI_CODING_AGENT_DIR", ".pi/agent").join("mcp.json"))?,
            "opencode" => {
                let dir = config("XDG_CONFIG_HOME", ".config").join("opencode");
                for file in ["opencode.json", "opencode.jsonc"] {
                    check_name(&dir.join(file))?;
                }
            }
            _ => return Err("Unknown agent".into()),
        }
        let url = format!("http://127.0.0.1:{}/mcp", super::port()?);
        let output = Command::new(&self.path)
            .args(registration(self.kind, &url)?)
            .current_dir(home)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err(format!(
                "{} MCP installation failed ({})",
                self.label, output.status
            ));
        }
        Ok(format!(
            "Registered {NAME} in {}. Restart the agent.",
            self.label
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registration_uses_user_scope_and_loopback() -> Result<(), String> {
        let url = "http://127.0.0.1:7456/mcp";
        for kind in ["claude", "codex", "opencode", "pi"] {
            let args = registration(kind, url)?;
            assert_eq!(args.last().map(String::as_str), Some(url));
            assert!(args.iter().any(|a| a == NAME));
            if kind == "opencode" {
                assert!(args.contains(&"--global".into()));
            }
            if kind == "claude" {
                assert!(args.contains(&"user".into()));
            }
        }
        Ok(())
    }
}
