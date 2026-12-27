//! Services that send too much, or in very many pieces.

use super::*;

/// 1 MB, again and again. The server gives up when nobody listens any more.
fn flood(first: &str, piece: &str, count: usize) -> Vec<String> {
    let mut pieces = vec![first.to_owned()];
    pieces.extend((0..count).map(|_| piece.repeat(1024 * 1024 / piece.len())));
    pieces
}

#[test]
fn a_service_that_never_stops_is_cut_off() {
    for (status, first, piece) in [
        ("200 OK", "data: ", "x"),
        ("500 Oh no", "", "x"),
        ("200 OK", "", "data: {\"choices\":[{\"delta\":{\"content\":\"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\"}}]}\n\n"),
    ] {
        // Of the last one only the text counts, which is less than half.
        let (address, _heard) = serve(vec![(status, flood(first, piece, 100))]);
        let mut model = model(&address);
        model.start(&[Message::user("Hi")], Path::new(""), Effort::Off);
        let problem = wait(&mut model).err().expect("it has to end");
        assert!(problem.contains("sent far too much"), "{status}: {problem}");
        model.close();
    }
    let (address, _heard) = serve(vec![("200 OK", flood("[", " ", 20))]);
    let problem = models::find(&Service::new(&address, ""), None).unwrap_err();
    assert!(problem.contains("sent far too much"), "{problem}");
}
