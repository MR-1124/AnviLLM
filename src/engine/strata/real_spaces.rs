//! Whether an edit works when the model remembers a piece of a file with other spaces: the question shows the lines
//! with four spaces, and in the file they have tabs. `real_spaces -- --ignored --nocapture`, with what `real_model.rs`
//! needs.

use super::real_tools::Chat;
use super::Strata;
use crate::engine::Connection;
use crate::tools::Answer;

const PAGE: &str = "function drawEarth(time) {\n\tconst size = 12;\n\tif (time > 0) {\n\t\tsky.fillStyle = 'blue';\n\t\tsky.fill();\n\t}\n}\n";

#[test]
#[ignore = "needs the model and the graphics card"]
fn real_spaces() {
    let folder = std::env::temp_dir().join(format!("anvillm-spaces-{}", crate::storage::new_id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("earth.js"), PAGE).unwrap();
    let mut chat = Chat::new(Connection::open(Box::new(Strata::beside_program())), folder.clone());
    let shown = PAGE.replace('\t', "    ");
    chat.ask(
        &format!("This is in earth.js:\n\n```js\n{shown}```\n\nDon't read the file. Use one edit_file whose old_string is the three lines from `if` to `sky.fill();` as they stand above, and make the colour 'teal'."),
        Answer::Allow,
    );
    let after = std::fs::read_to_string(folder.join("earth.js")).unwrap();
    println!("SPACES {after:?}");
    chat.model.close();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(after, PAGE.replace("blue", "teal"), "only the colour changes, and the tabs stay");
}
