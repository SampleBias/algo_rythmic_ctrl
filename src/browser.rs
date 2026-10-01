use serde::Deserialize;
use serde_json::{json, Value};
use std::{path::PathBuf, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines},
    process::{Child, ChildStdin, ChildStdout, Command},
    time::timeout,
};

#[derive(Debug, Deserialize, Clone)]
pub struct Snapshot {
    pub code: String,
    pub active_code: String,
    pub started: bool,
    pub error: Option<String>,
    pub url: String,
    pub undo_count: usize,
    pub redo_count: usize,
}

#[derive(Debug)]
pub struct BrowserError {
    pub code: String,
    pub message: String,
}

impl std::fmt::Display for BrowserError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}
impl std::error::Error for BrowserError {}

impl BrowserError {
    fn transport(message: impl Into<String>) -> Self {
        Self {
            code: "transport".into(),
            message: message.into(),
        }
    }
}

pub struct Browser {
    child: Child,
    input: ChildStdin,
    output: Lines<BufReader<ChildStdout>>,
    next_id: u64,
}

impl Browser {
    pub async fn launch(
        executable: Option<&PathBuf>,
        headless: bool,
    ) -> Result<Self, BrowserError> {
        let script = std::env::var_os("ALGO_BROWSER_BRIDGE")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("browser/bridge.mjs")
            });
        if !script.is_file() {
            return Err(BrowserError::transport("Browser bridge missing. Run from the source checkout or set ALGO_BROWSER_BRIDGE to browser/bridge.mjs."));
        }
        let mut child = Command::new("node")
            .arg(script)
            .env_remove("GROQ_API_KEY")
            .env_remove("TYPESAFE_API_KEY")
            .env_remove("JEV_API_KEY")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| {
                BrowserError::transport(format!(
                    "Could not start browser bridge: {e}. Install Node.js 22+ and run npm install."
                ))
            })?;
        let mut bridge = Self {
            input: child.stdin.take().unwrap(),
            output: BufReader::new(child.stdout.take().unwrap()).lines(),
            child,
            next_id: 0,
        };
        bridge
            .call(json!({"action":"launch", "headless":headless, "executable_path":executable}))
            .await?;
        Ok(bridge)
    }

    pub async fn call(&mut self, mut message: Value) -> Result<Value, BrowserError> {
        self.next_id += 1;
        let id = self.next_id;
        message["id"] = json!(id);
        let encoded = format!("{}\n", message);
        let request = async {
            self.input
                .write_all(encoded.as_bytes())
                .await
                .map_err(|e| BrowserError::transport(e.to_string()))?;
            self.input
                .flush()
                .await
                .map_err(|e| BrowserError::transport(e.to_string()))?;
            loop {
                let line = self.output.next_line().await.map_err(|e| BrowserError::transport(e.to_string()))?
                    .ok_or_else(|| BrowserError::transport("Browser bridge exited. Check Node.js, npm install, and npm run browser:install."))?;
                let response: Value = serde_json::from_str(&line).map_err(|e| {
                    BrowserError::transport(format!("Invalid browser response: {e}"))
                })?;
                // A canceled caller can leave a response in the pipe. Never misattribute it.
                if response["id"].as_u64().is_some_and(|seen| seen < id) {
                    continue;
                }
                if response["id"].as_u64() != Some(id) {
                    return Err(BrowserError::transport("Browser response ID mismatch."));
                }
                if response["ok"] == true {
                    return Ok(response["result"].clone());
                }
                return Err(BrowserError {
                    code: response["error"]["code"]
                        .as_str()
                        .unwrap_or("browser")
                        .into(),
                    message: response["error"]["message"]
                        .as_str()
                        .unwrap_or("Browser operation failed.")
                        .into(),
                });
            }
        };
        match timeout(Duration::from_secs(110), request).await {
            Ok(result) => result,
            Err(_) => {
                let _ = self.child.kill().await;
                Err(BrowserError::transport(
                    "Browser bridge timed out and was terminated. Restart live mode.",
                ))
            }
        }
    }

    pub async fn snapshot(&mut self, action: &str) -> Result<Snapshot, BrowserError> {
        let value = self.call(json!({"action":action})).await?;
        serde_json::from_value(value)
            .map_err(|e| BrowserError::transport(format!("Unexpected Strudel state: {e}")))
    }

    pub async fn close(&mut self) {
        let _ = timeout(Duration::from_secs(5), self.call(json!({"action":"close"}))).await;
        if timeout(Duration::from_secs(3), self.child.wait())
            .await
            .is_err()
        {
            let _ = self.child.kill().await;
        }
    }
}
