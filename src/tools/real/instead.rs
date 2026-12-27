//! Models know other computers and try their commands. This says which tool does the same here.

pub fn instead(program: &str) -> &'static str {
    match program {
        "sed" | "awk" | "cat" | "head" | "tail" | "less" | "more" | "type" | "get-content" => {
            " To see lines of a file, use read_file with offset and limit. To change them, use edit_file."
        }
        "grep" | "rg" | "findstr" | "select-string" => " To search, use search_file.",
        "ls" | "dir" | "find" | "tree" | "get-childitem" => " To see a folder, use list_dir.",
        "node" | "python" | "python3" | "py" => " To check a file for errors, use verify_file.",
        _ => "",
    }
}
