use reqwest::Client;
use serde::{Deserialize, Serialize};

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
    pub model: String,
    pub history: Vec<Message>,
}

impl GroqClient {
    const API_URL: &str = "https://api.groq.com/openai/v1/chat/completions";

    pub fn new(api_key: String, model: String) -> Self {
        Self {
            client: Client::new(),
            api_key,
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
        };

        let response = self
            .client
            .post(Self::API_URL)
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
        };

        let response = self
            .client
            .post(Self::API_URL)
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
}
