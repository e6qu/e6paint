fn main() -> Result<(), String> {
    env_logger::init();
    let args: Vec<_> = std::env::args().skip(1).collect();
    use std::io::IsTerminal;
    if std::io::stderr().is_terminal()
        && args.first().is_some_and(|s| {
            !matches!(
                s.as_str(),
                "update" | "--version" | "--release-info" | "schema" | "serve" | "mcp"
            )
        })
    {
        match e6_app::server::release_notice("e6paint-cli") {
            Ok(Some(version)) => {
                eprintln!("E6Paint {version} is available. Run e6paint-cli update.")
            }
            Ok(None) => {}
            Err(e) => eprintln!("Could not check for updates: {e}"),
        }
    }
    e6_app::server::cli_commands("e6paint-cli", &args)
}
