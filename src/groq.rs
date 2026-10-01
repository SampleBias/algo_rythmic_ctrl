use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;
use tokio::sync::mpsc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

impl Message {
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: "system".into(),
            content: content.into(),
        }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: "user".into(),
            content: content.into(),
        }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: "assistant".into(),
            content: content.into(),
        }
    }
}

#[derive(Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<Message>,
    temperature: f32,
    stream: bool,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: ResponseMessage,
}

#[derive(Deserialize)]
struct ResponseMessage {
    content: String,
}

pub struct GroqClient {
    client: Client,
    api_key: String,
    api_url: String,
    pub model: String,
    pub history: Vec<Message>,
}

impl GroqClient {
    const API_URL: &str = "https://api.groq.com/openai/v1/chat/completions";

    pub fn new(api_key: String, model: String) -> Self {
        Self {
            client: Client::builder()
                .connect_timeout(Duration::from_secs(15))
                .timeout(Duration::from_secs(120))
                .build()
                .expect("HTTP client"),
            api_key,
            api_url: std::env::var("GROQ_API_URL").unwrap_or_else(|_| Self::API_URL.into()),
            model,
            history: Vec::new(),
        }
    }

    pub fn set_system_prompt(&mut self, prompt: String) {
        if self.history.is_empty() || self.history[0].role != "system" {
            self.history.insert(0, Message::system(prompt));
        } else {
            self.history[0] = Message::system(prompt);
        }
    }

    pub fn push_user(&mut self, content: String) {
        self.history.push(Message::user(content));
    }

    pub fn push_assistant(&mut self, content: String) {
        self.history.push(Message::assistant(content));
    }

    pub fn clear_history(&mut self) {
        let system = if !self.history.is_empty() && self.history[0].role == "system" {
            Some(self.history[0].clone())
        } else {
            None
        };
        self.history.clear();
        if let Some(msg) = system {
            self.history.push(msg);
        }
    }

    pub async fn send(&self) -> Result<String, Box<dyn std::error::Error>> {
        let request = ChatRequest {
            model: self.model.clone(),
            messages: self.history.clone(),
            temperature: 0.7,
            stream: false,
        };

        let response = self
            .client
            .post(&self.api_url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .json(&request)
            .send()
            .await?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(format!("Groq API error ({}): {}", status, body).into());
        }

        let chat_response: ChatResponse = response.json().await?;
        let content = chat_response
            .choices
            .into_iter()
            .next()
            .map(|c| c.message.content)
            .unwrap_or_default();

        Ok(content)
    }

    /// Single-shot: send messages without touching history.
    #[allow(dead_code)]
    pub async fn send_oneshot(
        &self,
        messages: Vec<Message>,
    ) -> Result<String, Box<dyn std::error::Error>> {
        let request = ChatRequest {
            model: self.model.clone(),
            messages,
            temperature: 0.7,
            stream: false,
        };

        let response = self
            .client
            .post(&self.api_url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .json(&request)
            .send()
            .await?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(format!("Groq API error ({}): {}", status, body).into());
        }

        let chat_response: ChatResponse = response.json().await?;
        let content = chat_response
            .choices
            .into_iter()
            .next()
            .map(|c| c.message.content)
            .unwrap_or_default();

        Ok(content)
    }

    pub fn is_configured(&self) -> bool {
        !self.api_key.trim().is_empty() && !self.api_key.starts_with("your_")
    }

    /// Keep the system prompt plus a bounded conversation. Browser state is
    /// supplied afresh on every live request, including after undo/manual edits.
    pub fn compact_history(&mut self) {
        if self.history.len() > 13 {
            self.history.drain(1..self.history.len() - 12);
        }
    }

    pub async fn stream(&self, sender: mpsc::Sender<String>) -> Result<String, String> {
        if !self.is_configured() {
            return Err(
                "Set GROQ_API_KEY in .env to compose. Browser controls and :open work without it."
                    .into(),
            );
        }
        let request = ChatRequest {
            model: self.model.clone(),
            messages: self.history.clone(),
            temperature: 0.7,
            stream: true,
        };
        let mut response = self
            .client
            .post(&self.api_url)
            .bearer_auth(&self.api_key)
            .json(&request)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(format!("Groq API error ({status}): {body}"));
        }
        let mut decoder = SseDecoder::default();
        let mut result = String::new();
        while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
            for delta in decoder.feed(&chunk)? {
                result.push_str(&delta);
                if result.len() > 262144 {
                    return Err("Generated response exceeds 256 KiB.".into());
                }
                sender
                    .send(delta)
                    .await
                    .map_err(|_| "Generation canceled".to_string())?;
            }
            if decoder.done {
                break;
            }
        }
        if !decoder.done || !decoder.finished {
            return Err(
                "The model stream ended before a complete response. Nothing was applied.".into(),
            );
        }
        if result.trim().is_empty() {
            return Err("The model returned an empty response.".into());
        }
        Ok(result)
    }
}

#[derive(Default)]
struct SseDecoder {
    buffer: Vec<u8>,
    done: bool,
    finished: bool,
}

impl SseDecoder {
    fn feed(&mut self, bytes: &[u8]) -> Result<Vec<String>, String> {
        self.buffer.extend_from_slice(bytes);
        if self.buffer.len() > 1048576 {
            return Err("Oversized model stream event.".into());
        }
        let mut deltas = Vec::new();
        while let Some(end) = self.buffer.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.buffer.drain(..=end).collect();
            let line = std::str::from_utf8(&line)
                .map_err(|e| e.to_string())?
                .trim();
            let Some(data) = line.strip_prefix("data:").map(str::trim) else {
                continue;
            };
            if data == "[DONE]" {
                self.done = true;
                break;
            }
            let event: Value =
                serde_json::from_str(data).map_err(|e| format!("Invalid stream event: {e}"))?;
            if let Some(error) = event.get("error") {
                return Err(format!("Model streaming error: {error}"));
            }
            if let Some(reason) = event["choices"][0]["finish_reason"].as_str() {
                if reason != "stop" {
                    return Err(format!(
                        "Model stopped with '{reason}'; incomplete code was not applied."
                    ));
                }
                self.finished = true;
            }
            if let Some(delta) = event["choices"][0]["delta"]["content"].as_str() {
                deltas.push(delta.into());
            }
        }
        Ok(deltas)
    }
}

#[cfg(test)]
mod streaming_tests {
    use super::*;
    #[test]
    fn handles_network_chunks_inside_utf8_and_crlf() {
        let event = "data: {\"choices\":[{\"delta\":{\"content\":\"musique é 🎶\"}}]}\r\n\r\ndata: {\"choices\":[{\"finish_reason\":\"stop\",\"delta\":{}}]}\n\ndata: [DONE]\n\n";
        let mut decoder = SseDecoder::default();
        let mut output = String::new();
        for byte in event.as_bytes() {
            for delta in decoder.feed(&[*byte]).unwrap() {
                output.push_str(&delta);
            }
        }
        assert_eq!(output, "musique é 🎶");
        assert!(decoder.done && decoder.finished);
    }
    #[test]
    fn rejects_truncated_model_output() {
        assert!(SseDecoder::default()
            .feed(b"data: {\"choices\":[{\"finish_reason\":\"length\"}]}\n")
            .is_err());
    }
}
