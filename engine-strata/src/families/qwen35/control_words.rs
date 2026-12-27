//! Keeps a file or message from pretending to be a part of the chat's structure.

/// Tags that the model takes for structure although they are not control tokens everywhere.
pub const STRUCTURE: [&str; 10] = [
    "<tool_call>", "</tool_call>", "<tool_response>", "</tool_response>", "<think>", "</think>",
    "<function=", "</function>", "<parameter=", "</parameter>",
];
