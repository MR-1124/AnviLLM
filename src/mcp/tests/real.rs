//! A look at a real server, without the window and without a model:
//! `ANVILLM_MCP_TEST='npx @playwright/mcp' cargo test mcp::tests::real -- --ignored --nocapture`
//! With `ANVILLM_MCP_CALL='name {"some": "arguments"}'` it also calls one of its tools.

use super::*;

#[test]
#[ignore = "needs a server in ANVILLM_MCP_TEST"]
fn real_server() {
    let mut words = command_line::split(&std::env::var("ANVILLM_MCP_TEST").unwrap()).unwrap();
    let command = words.remove(0);
    let mut server = Server::new("real", &command, words);
    let began = Instant::now();
    server.tools = running::with(&server, &GO, |session| session.tools(&GO)).unwrap();
    println!("{} tools after {:.1} s, about {} tokens in every chat", server.tools.len(), began.elapsed().as_secs_f32(), Mcp::tokens(&server));
    for tool in &server.tools {
        println!("  {}{}", tool.name, if Mcp::can_be_used(&server, tool) { "" } else { " (can't be used)" });
    }
    if let Ok(call) = std::env::var("ANVILLM_MCP_CALL") {
        let (tool, arguments) = call.split_once(' ').unwrap();
        println!("{:?}", call_with(&server, tool, serde_json::from_str(arguments).unwrap(), &GO));
    }
    running::stop("real");
    std::thread::sleep(Duration::from_secs(2));
}
