//! One long chat with thinking and tools that changes the same made-up page again and again, until
//! the chat is nearly full: what each round reads, and how fast it writes.
//!
//! `real_long_edits -- --ignored --nocapture`, with what `real_model.rs` needs.

use super::real_tools::Chat;
use super::Strata;
use crate::engine::Connection;
use crate::tools::Answer;

pub(super) fn page() -> String {
    let mut page = String::from("<!DOCTYPE html>\n<html>\n<head><title>Solar system</title></head>\n<body>\n<canvas id=\"sky\"></canvas>\n<script>\nconst sky = document.getElementById('sky').getContext('2d');\n");
    let planets = ["Mercury", "Venus", "Earth", "Mars", "Jupiter", "Saturn", "Uranus", "Neptune"];
    for (n, name) in planets.iter().enumerate() {
        page += &format!(
            "\n// {name}\nfunction draw{name}(time) {{\n  const distance = {};\n  const size = {};\n  const angle = time / {};\n  const x = 600 + distance * Math.cos(angle);\n  const y = 400 + distance * Math.sin(angle);\n  const light = sky.createRadialGradient(x - size / 3, y - size / 3, size / 10, x, y, size);\n  light.addColorStop(0, '#ffffff');\n  light.addColorStop(0.4, 'hsl({}, 60%, 55%)');\n  light.addColorStop(1, '#000000');\n  sky.fillStyle = light;\n  sky.beginPath();\n  sky.arc(x, y, size, 0, Math.PI * 2);\n  sky.fill();\n  sky.fillText('{name}', x + size, y + size);\n}}\n",
            60 + n * 45, 6 + n * 3, 300 + n * n * 170, n * 45,
        );
    }
    page + "\nfunction draw(time) {\n  sky.clearRect(0, 0, 1200, 800);\n  for (const one of [drawMercury, drawVenus, drawEarth, drawMars, drawJupiter, drawSaturn, drawUranus, drawNeptune]) one(time);\n  requestAnimationFrame(draw);\n}\nrequestAnimationFrame(draw);\n</script>\n</body>\n</html>\n"
}

#[test]
#[ignore = "needs the model and the graphics card"]
fn real_long_edits() {
    let folder = std::env::temp_dir().join(format!("anvillm-long-edits-{}", crate::storage::new_id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("solar.html"), page()).unwrap();
    let mut chat = Chat::new(Connection::open(Box::new(Strata::beside_program())), folder.clone());
    for wish in ["Give Earth blue seas, green land and white clouds", "Give Saturn rings", "Give Jupiter bands and a red spot", "Give Mars a rusty texture with white poles", "Add a glowing sun in the middle", "Add 200 twinkling stars behind it all", "Give Earth a moon", "Make the clouds of Earth move"] {
        chat.ask(&format!("{wish} in solar.html. Read the whole file first, then change it."), Answer::AllowForChat);
    }
    chat.model.close();
    std::fs::remove_dir_all(&folder).unwrap();
}
