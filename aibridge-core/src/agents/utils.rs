use crate::message::ChatMessage;

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

pub fn build_input_messages(instructions: &str, input: &str) -> Vec<ChatMessage> {
    vec![ChatMessage::system(instructions), ChatMessage::user(input)]
}

pub fn extract_final_message(messages: &[ChatMessage]) -> Option<&ChatMessage> {
    messages.iter().rev().find(|m| m.role == "assistant")
}

pub fn extract_final_output(messages: &[ChatMessage]) -> Option<String> {
    extract_final_message(messages).and_then(|m| m.content.clone())
}

pub fn extract_response_messages(messages: &[ChatMessage]) -> Vec<ChatMessage> {
    messages
        .iter()
        .filter(|m| m.role == "assistant" || m.role == "tool")
        .cloned()
        .collect()
}

pub fn merge_tags(base: Vec<String>, additional: Vec<String>) -> Vec<String> {
    let mut merged = Vec::with_capacity(base.len() + additional.len());
    for tag in base.into_iter().chain(additional.into_iter()) {
        if !merged.contains(&tag) {
            merged.push(tag);
        }
    }
    merged
}
