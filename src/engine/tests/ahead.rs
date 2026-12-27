use super::*;

/// A model that reads slowly, and says which jobs it got and which it read to the end.
fn reader(wants: bool) -> (Connection, Receiver<(bool, bool)>, Sender<()>) {
    let (tell, told) = channel();
    let (go, wait) = channel();
    let model = puppet(move |link| {
        let link = if wants { link.reading_ahead() } else { link };
        link.serve(INFO, |job| {
            if job.ahead {
                job.reading(1, 4);
                while !job.stopped() && wait.try_recv().is_err() {
                    std::thread::sleep(Duration::from_millis(1));
                }
            } else {
                job.write("Yes");
            }
            let _ = tell.send((job.ahead, !job.stopped()));
            Ok(Usage::default())
        });
        Ok(())
    });
    (model, told, go)
}

fn chat() -> Vec<Message> {
    vec![Message::user("One"), reply("1")]
}

fn ahead(model: &mut Connection, chat: &[Message]) {
    model.read_ahead(chat, Path::new("pictures"), Effort::High);
}

#[test]
fn the_next_question_waits_for_what_helps_it() {
    let (mut model, told, go) = reader(true);
    let mut chat = chat();
    ahead(&mut model, &chat);
    chat.push(Message::user("Two"));
    model.start(&chat, Path::new("pictures"), Effort::High);
    wait("the part that is read", || {
        model.poll();
        model.reading() == Some(0.25)
    });
    go.send(()).unwrap();
    assert_eq!(answer(&mut model).text, "Yes");
    assert_eq!(told.try_iter().collect::<Vec<_>>(), [(true, true), (false, true)]);
    assert!(!model.reads_ahead());
}

#[test]
fn another_question_does_not_wait() {
    let mut other = chat();
    other[1] = reply("one");
    other.push(Message::user("Two"));
    let mut same = chat();
    same.push(Message::user("Two"));
    for (chat_then, effort) in [(other, Effort::High), (same, Effort::Low)] {
        let (mut model, told, _go) = reader(true);
        ahead(&mut model, &chat());
        assert!(model.reads_ahead());
        model.start(&chat_then, Path::new("pictures"), effort);
        assert_eq!(answer(&mut model).text, "Yes");
        assert!(!told.try_iter().any(|job| job == (true, true)));
    }
}

#[test]
fn a_stop_ends_it_too() {
    let (mut model, told, _go) = reader(true);
    ahead(&mut model, &chat());
    model.stop();
    assert!(!model.reads_ahead());
    assert_eq!(ask(&mut model, &chat()).text, "Yes");
    assert!(!told.try_iter().any(|job| job == (true, true)));
    ahead(&mut model, &chat());
    assert!(model.close());
}

/// Cloud services and other engines never see a chat before there is a question.
#[test]
fn only_a_model_that_wants_it_gets_it() {
    let (mut model, told, _go) = reader(false);
    ahead(&mut model, &chat());
    assert_eq!(ask(&mut model, &chat()).text, "Yes");
    assert_eq!(told.try_iter().collect::<Vec<_>>(), [(false, true)]);

    let mut cloud = Connection::open(Box::new(Far));
    ahead(&mut cloud, &chat());
    assert!(!cloud.reads_ahead());
}

struct Far;

impl Model for Far {
    fn name(&self) -> String {
        "Far".to_owned()
    }

    fn cloud(&self) -> Option<String> {
        Some("example.com".to_owned())
    }

    fn run(self: Box<Self>, link: Link) -> Result<(), String> {
        link.reading_ahead().serve(INFO, |_| panic!("nothing may be sent"));
        Ok(())
    }
}
