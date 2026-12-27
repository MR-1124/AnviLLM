//! How a chat is written down. The template itself is RustingStrata's; the turns are put together
//! here, so that exact answers fit in.

use rusting_strata::chat::{Json, Msg, Template};

use super::thinking::word;
use crate::prompt::{Role, Turn};
use crate::untrusted::Harmless;
use crate::ThinkEffort;

pub const BEGIN: &str = "<|im_start|>";
pub const END: &str = "<|im_end|>\n";
const USER: &str = "<|im_start|>user\n";

pub fn opening(thinking: bool) -> &'static str {
    if thinking { "<|im_start|>assistant\n<think>" } else { "<|im_start|>assistant\n<think></think>" }
}

/// Effort, tools and system prompt.
pub fn start_text(system: &str, tools: &[Json], effort: ThinkEffort) -> String {
    let template = Template::Qwen4 { effort: Some(word(effort)) };
    template.render(&[Msg::new("system", system)], tools, effort != ThinkEffort::Off, true, false)
}

pub fn turn(turn: &Turn, safe: &Harmless) -> String {
    match turn.role {
        Role::User => format!("{USER}{}{END}", safe.foreign(&turn.text)),
        Role::Tool => format!("<|im_start|>tool\n{}\n{END}", safe.foreign(&turn.text)),
        Role::Assistant => format!(
            "<|im_start|>assistant\n<think>{}</think>{}{END}",
            safe.foreign(turn.thoughts.trim()),
            safe.own(turn.text.trim()),
        ),
    }
}

/// The text comes under the pictures, as the old engine has it.
pub fn around_pictures(turn: &Turn, safe: &Harmless) -> (String, String) {
    (USER.to_owned(), format!("\n{}", safe.foreign(&turn.text)).trim_end().to_owned() + END)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusting_strata::chat::tool_def;

    const TOOLS: &str = r#"[{"type":"function","function":{"name":"read_file","description":"Reads","parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"]}}}]"#;
    const SAFE: Harmless = Harmless { control: &[], structure: &super::super::control_words::STRUCTURE };

    fn said(role: Role, thoughts: &str, text: &str) -> Turn {
        Turn { thoughts: thoughts.into(), ..Turn::new(role, text) }
    }

    #[test]
    fn a_picture_alone_leaves_no_empty_line() {
        let under = |text| around_pictures(&said(Role::User, "", text), &SAFE).1;
        assert_eq!(under("Look"), "\nLook<|im_end|>\n");
        assert_eq!(under(""), "<|im_end|>\n");
    }

    #[test]
    fn turn_by_turn_is_the_same_as_the_whole_template() {
        let call = "I look.<tool_call>\n<function=read_file>\n<parameter=path>\na.txt\n</parameter>\n</function>\n</tool_call>";
        let turns = [
            said(Role::User, "", "Read a.txt"),
            said(Role::Assistant, "Hm.\n", call),
            said(Role::Tool, "", "hello"),
            said(Role::Assistant, "", " Done. "),
            said(Role::User, "", "Thanks"),
        ];
        let tools: Vec<Json> = serde_json::from_str(TOOLS).unwrap();
        let tools: Vec<_> = tools.iter().map(|tool| tool_def(tool).unwrap()).collect();
        for effort in super::super::thinking::EFFORTS {
            let thinking = effort != ThinkEffort::Off;
            let mut ours = start_text("Be kind.", &tools, effort);
            ours.extend(turns.iter().map(|one| turn(one, &SAFE)));
            ours += opening(thinking);

            let mut all = vec![Msg::new("system", "Be kind.")];
            all.extend(turns.iter().map(|turn| {
                let role = match turn.role {
                    Role::User => "user",
                    Role::Assistant => "assistant",
                    Role::Tool => "tool",
                };
                let reasoning = (turn.role == Role::Assistant).then(|| turn.thoughts.clone());
                Msg { reasoning, ..Msg::new(role, &turn.text) }
            }));
            let template = Template::Qwen4 { effort: Some(word(effort)) };
            assert_eq!(ours, template.render(&all, &tools, thinking, true, true));
        }
    }
}
