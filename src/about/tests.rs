use super::{credits, licenses, maker};

/// The words that each license asks for, in the window and in the file.
#[test]
fn everyone_is_named() {
    let shown: String = credits::list().iter().map(|credit| format!("{} {} {}\n", credit.name, credit.about, credit.license)).collect();
    let text = licenses::text();
    let mut words = vec!["Nevit Dilmen", "3DPX-002739", "Adobe Glyph List"];
    if cfg!(feature = "strata") {
        words.push("Uses RustingStrata by Vasyl Trefilov.");
    }
    for words in words {
        assert!(shown.contains(words), "{words} is missing in About");
        assert!(text.contains(words), "{words} is missing in the licenses");
    }
    assert!(shown.contains("CC BY 4.0"));
    assert_eq!(text.matches("SIL OPEN FONT LICENSE").count(), 4);
}

/// `tools/make_licenses.py` has to run again when the libraries have changed.
#[test]
fn library_licenses_are_up_to_date() {
    let lists = [include_str!("../../data/library-licenses.txt"), include_str!("../../data/library-licenses-linux.txt")];
    let lock = include_str!("../../Cargo.lock").replace("\r\n", "\n");
    assert!(licenses::library_count() > 100);
    for line in lists.iter().flat_map(|list| list.lines().take_while(|line| !line.is_empty())) {
        let (name, version) = line.split_once(':').unwrap().0.split_once(' ').unwrap();
        let package = format!("name = \"{name}\"\nversion = \"{version}\"\n");
        assert!(lock.contains(&package), "Run tools/make_licenses.py again: {name} {version} has changed");
    }
}

#[test]
fn links_can_be_opened() {
    let list = credits::list();
    let links = list.iter().flat_map(|credit| [credit.page.as_str(), credit.license_page.as_str()]);
    for link in links.chain([maker::DONATE]).filter(|link| !link.is_empty()) {
        assert!(link.starts_with("https://"), "{link}");
    }
}
