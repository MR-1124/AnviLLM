//! Documents are read by the program itself, started once more. The other tests read them in their own process.

use std::fs::File;
use std::path::Path;
use std::process::{Command, Stdio};

fn read(kind: &str, input: Stdio) -> String {
    let mut program = Command::new(env!("CARGO_BIN_EXE_anvillm-gui"));
    let output = program.args(["--read-document", kind]).stdin(input).output().unwrap();
    String::from_utf8(output.stdout).unwrap()
}

fn sample(name: &str) -> Stdio {
    File::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/documents").join(name)).unwrap().into()
}

#[test]
fn a_word_file_made_by_libreoffice() {
    let answer = read("word", sample("letter.docx"));
    for part in ["Räksmörgås & “citat” – kostar 5 €.", "# Intro", "| Namn | Antal | Pris |", "- ett\\n- två\\n", "1. first\\n2. second\\n"] {
        assert!(answer.contains(part), "{part} is not in {answer}");
    }
    assert!(answer.starts_with("{\"Ok\":"));
}

#[test]
fn pdf_files_open_and_locked() {
    let text = "--- Page 1 of 2 ---\\n\\nRäksmörgås\\ncosts 5 € today\\n\\n--- Page 2 of 2 ---\\n\\nSecond page";
    for name in ["letter.pdf", "protected.pdf"] {
        let answer = read("pdf", sample(name));
        assert!(answer.contains(text), "{name}: {answer}");
    }
    assert!(read("pdf", sample("locked.pdf")).contains("it needs a password"));
}

#[test]
fn nonsense_gets_a_reason_and_opens_no_window() {
    assert!(read("word", Stdio::null()).starts_with("{\"Err\":"));
    assert_eq!(read("something", Stdio::null()), "");
}
