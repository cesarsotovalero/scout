//! The model layer: any server with the OpenAI-style HTTP interface, such as Ollama, llama.cpp or vLLM.
//! Nothing else in the code knows which model answers.

use anyhow::{Context, Result, ensure};
use clap::Args;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

#[derive(Debug, Clone, Args)]
pub struct Server {
    /// Address of the server that runs the models, up to and including `/v1`.
    #[arg(
        long,
        env = "SCOUT_MODEL_URL",
        default_value = "http://localhost:11434/v1",
        global = true
    )]
    pub model_url: String,
    /// Model that turns text into vectors.
    #[arg(
        long,
        env = "SCOUT_EMBEDDING_MODEL",
        default_value = "embeddinggemma",
        global = true
    )]
    pub embedding_model: String,
    /// Model that reads a thesis.
    #[arg(
        long,
        env = "SCOUT_CHAT_MODEL",
        default_value = "ministral-3:3b",
        global = true
    )]
    pub chat_model: String,
    /// Key for a server that asks for one.
    #[arg(long, env = "SCOUT_MODEL_KEY", hide_env_values = true, global = true)]
    pub model_key: Option<String>,
}

#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    server: Server,
}

impl Client {
    pub fn new(server: Server) -> Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(300))
            .build()?;
        Ok(Self { http, server })
    }

    pub fn embedding_model(&self) -> &str {
        &self.server.embedding_model
    }

    async fn post<T: DeserializeOwned>(&self, path: &str, body: Value) -> Result<T> {
        let url = format!("{}/{path}", self.server.model_url.trim_end_matches('/'));
        let mut request = self.http.post(&url).json(&body);
        if let Some(key) = &self.server.model_key {
            request = request.bearer_auth(key);
        }
        let answer = request
            .send()
            .await
            .with_context(|| format!("no model server at {url}"))?;
        let status = answer.status();
        let text = answer.text().await?;
        ensure!(
            status.is_success(),
            "{url} answered {status}: {}",
            text.chars().take(300).collect::<String>()
        );
        serde_json::from_str(&text).with_context(|| format!("{url} gave an answer of an unknown form"))
    }

    /// One vector of length 1 for each text, in the same order.
    pub async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        #[derive(Deserialize)]
        struct Answer {
            data: Vec<Row>,
        }
        #[derive(Deserialize)]
        struct Row {
            index: usize,
            embedding: Vec<f32>,
        }
        let body = json!({ "model": self.server.embedding_model, "input": texts });
        let mut answer: Answer = self.post("embeddings", body).await?;
        answer.data.sort_by_key(|r| r.index);
        ensure!(
            answer.data.len() == texts.len(),
            "asked for {} vectors, got {}",
            texts.len(),
            answer.data.len()
        );
        Ok(answer
            .data
            .into_iter()
            .map(|r| unit_length(r.embedding))
            .collect())
    }

    /// An answer that follows a JSON schema.
    pub async fn answer<T: DeserializeOwned>(&self, task: &str, input: &str, schema: Value) -> Result<T> {
        #[derive(Deserialize)]
        struct Answer {
            choices: Vec<Choice>,
        }
        #[derive(Deserialize)]
        struct Choice {
            message: Message,
        }
        #[derive(Deserialize)]
        struct Message {
            content: String,
        }
        let body = json!({
            "model": self.server.chat_model,
            "messages": [{ "role": "system", "content": task }, { "role": "user", "content": input }],
            "response_format": {
                "type": "json_schema",
                "json_schema": { "name": "answer", "strict": true, "schema": schema },
            },
            "temperature": 0,
            // A model that goes on for longer than this repeats itself.
            "max_tokens": 1500,
        });
        let answer: Answer = self.post("chat/completions", body).await?;
        let content = &answer
            .choices
            .first()
            .context("the model gave no answer")?
            .message
            .content;
        serde_json::from_str(content).with_context(|| format!("the model gave an unusable answer: {content}"))
    }
}

pub(crate) fn unit_length(mut vector: Vec<f32>) -> Vec<f32> {
    let length = vector.iter().map(|x| x * x).sum::<f32>().sqrt();
    if length > 0.0 {
        vector.iter_mut().for_each(|x| *x /= length);
    }
    vector
}
