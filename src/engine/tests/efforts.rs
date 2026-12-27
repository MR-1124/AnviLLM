//! The thinking levels come from the model.

use super::*;

#[test]
fn a_model_is_only_asked_for_levels_it_has() {
    let efforts = Offered::those(|effort| matches!(effort, Effort::High | Effort::Off)).usually(Effort::Off);
    let (out, asked) = channel();
    let mut model = puppet(move |link| {
        link.serve(Info { efforts, ..INFO }, |job| {
            out.send(job.request.effort).unwrap();
            Ok(Usage::default())
        });
        Ok(())
    });
    wait("loading", || model.info().is_some());
    assert_eq!(model.efforts(), efforts, "the menu shows these");
    for (wish, got) in [(Effort::XHigh, Effort::High), (Effort::Low, Effort::High), (Effort::Off, Effort::Off), (Effort::Usual, Effort::Off)] {
        model.start(&[Message::user("Hi")], Path::new(""), wish);
        answer(&mut model);
        assert_eq!(asked.recv().unwrap(), got);
    }
}
