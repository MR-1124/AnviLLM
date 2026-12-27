//! `verify_file` with whole pages. Needs Node, like the tool itself.

use super::*;

fn check(page: &str) -> Outcome {
    Project::new(&[("a.html", page)]).run("verify_file", &[("path", "a.html")])
}

#[test]
fn modules_are_checked_too() {
    let good = check("<script type=\"module\">\nimport * as T from 'three';\nexport const a = await T.b();\n</script>");
    assert!(good.worked && good.for_model.contains("in 1 script(s)"), "{}", good.for_model);
    let bad = check("<p>\n<script type=\"module\">\nimport * as T from 'three';\nconst = 1;\n</script>");
    assert!(!bad.worked && bad.for_model.contains("a.html:4"), "{}", bad.for_model);
    let import = check("<script>\nimport * as T from 'three';\n</script>");
    assert!(!import.worked && import.for_model.ends_with("needs type=\"module\"."), "{}", import.for_model);
}

#[test]
fn a_page_without_its_end_is_not_good() {
    let lost = check("<script>let a = 1;</script>\n<script type=\"module\">\nlet b = 2;\n");
    assert!(!lost.worked && lost.for_model.contains("a.html:2: this <script> is never closed"), "{}", lost.for_model);
}

/// Only reads the page: the check works on a copy.
#[test]
#[ignore = "needs a page in ANVILLM_CHECK_PAGE"]
fn checks_a_page_from_outside() {
    let page = std::fs::read_to_string(std::env::var_os("ANVILLM_CHECK_PAGE").unwrap()).unwrap();
    println!("PAGE {}", check(&page).for_model);
}
