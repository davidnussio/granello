// Nasconde la console su Windows in release
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // `granello mcp …` è il server MCP: parte prima dell'app e non la avvia
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "mcp") {
        std::process::exit(granello_lib::run_mcp(&args[1..]));
    }
    granello_lib::run()
}
