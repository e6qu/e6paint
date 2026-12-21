fn main() -> Result<(), String> {
    env_logger::init();
    let args: Vec<_> = std::env::args().skip(1).collect();
    e6_app::server::mcp_stdio("e6paint-mcp", &args)
}
