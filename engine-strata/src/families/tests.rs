use super::made_up::MadeUp;
use super::qwen4::Qwen4;
use super::*;
use crate::pictures::Pictures;
use crate::small_model;
use crate::{start_text, Exact, Role, Scribe};

const QWEN4: &str = "Reasoning effort is set to {{ effort }} <think> {{ message.content }}";
const QWEN36: &str = "<think> {{ message.content }} <tool_call><function= <tool_response>";
const QWEN3: &str = "<think> {{ message.content }} <tool_call> {name, arguments} <tool_response>";

#[test]
fn the_model_file_says_which_family_it_is() {
    let of = |name, architecture, template| super::of(&small_model::open(name, architecture, template));
    assert_eq!(of("own", "qwen4exp", Some(QWEN4)).unwrap().name(), "Qwen4");
    assert_eq!(of("bare", "qwen4exp", None).unwrap().name(), "Qwen4");
    for (name, architecture) in [("small", "qwen35"), ("older", "qwen35moe")] {
        assert_eq!(of(name, architecture, Some(QWEN36)).unwrap().name(), "Qwen3.5");
    }
    let thinks = |name, template| super::thinks_unasked(&small_model::open(name, "qwen35", Some(template)));
    assert!(thinks("large", "{% if enable_thinking is defined and enable_thinking is false %}"));
    assert!(!thinks("little", "{% if enable_thinking is defined and enable_thinking is true %}"));
    for (name, architecture, template) in
        [("another talk", "qwen35", Some(QWEN3)), ("nothing said", "qwen35", None), ("flash", "qwen4exp", Some(QWEN36)), ("gemma", "gemma4", None)]
    {
        let problem = of(name, architecture, template).err().expect(architecture).to_string();
        assert!(problem.starts_with(&format!("AnviLLM doesn't support this model architecture yet ({architecture}).")));
        assert!(problem.contains("It supports Qwen4, Qwen3.5."));
    }
}

/// Before anything goes to the graphics card.
#[test]
fn an_unknown_model_is_not_loaded() {
    let model = small_model::file("unknown", "gemma4", None);
    let config = crate::Config { model: model.clone(), ..Default::default() };
    let problem = crate::with_model(&config, |_| Ok(())).unwrap_err().to_string();
    let _ = std::fs::remove_file(model);
    assert!(problem.starts_with("AnviLLM doesn't support this model architecture yet"), "{problem}");
}

#[test]
fn another_family_is_taken_at_its_word() {
    let tokenizer = small_model::tokenizer("made-up");
    let scribe = Scribe::new(&MadeUp, &tokenizer);
    let start = tokenizer.encode(&start_text(&MadeUp, "Hi.", "", ThinkEffort::Low).unwrap()).unwrap();
    let call = "Look.\n\n<tool_call>\n<function=read>\n<parameter=path>\na\n</parameter>\n</function>\n</tool_call>";
    let own = tokenizer.encode("So))Yes").unwrap();
    let turns = [
        Turn::new(Role::User, "[me] <think>"),
        Turn { thoughts: "Hm".into(), ..Turn::new(Role::Assistant, call) },
        Turn::new(Role::Tool, "b"),
        Turn { exact: Some(Exact { thinking: true, tokens: own }), ..Turn::new(Role::Assistant, "") },
    ];
    let none = Pictures::made_up(&[(1, (1, 1))]);
    let prompt = scribe.build(&start, &turns, false, &none).unwrap();
    assert_eq!(
        tokenizer.decode(&prompt.tokens).unwrap(),
        // `<think>` is a control token of the small model, whatever the family says.
        "Hi. 0 tools.[you] [\u{200B}me] <\u{200B}think>/[me] ((Hm))Look.[call read {\"path\": \"a\"}]/[result] b/[me] ((So))Yes/[me] "
    );
    let shows = Turn { pictures: vec![1], ..Turn::new(Role::User, "") };
    assert!(scribe.build(&start, &[shows], false, &none).is_err(), "it has no marks for pictures");
}

#[test]
fn the_window_gets_its_own_form() {
    let mut rewrite = MadeUp.for_window().unwrap();
    let text: String = ["So (a)", ")Yes ", "(b)"].map(|piece| rewrite.push(piece)).concat() + &rewrite.finish();
    assert_eq!(text, "So (a</think>Yes (b)");
    assert!(Qwen4.for_window().is_none(), "the window took its form from Qwen4");
}
