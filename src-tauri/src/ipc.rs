use crate::config::AppConfig;
use crate::monitor::network::NetworkAdapterInfo;
use crate::monitor::SystemMetrics;
use crate::storage::traffic::TrafficSummary;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeInfo {
    pub version: String,
    pub config_path: String,
    pub is_portable: bool,
    pub daemon_pid: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UiAction {
    pub tab: String,
    pub auto_check_update: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateSnapshot {
    pub config: AppConfig,
    pub metrics: SystemMetrics,
    pub adapters: Vec<NetworkAdapterInfo>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "cmd", content = "payload", rename_all = "snake_case")]
pub enum IpcCommand {
    GetState,
    GetMetrics,
    GetConfig,
    UpdateConfig(AppConfig),
    ResetConfig,
    ImportTrafficMonitorIni(String),
    ImportConfigToml(String),
    ExportConfigToml,
    GetAdapters,
    GetGpus,
    GetTrafficSummary(i64),
    ClearTrafficHistory,
    GetRuntimeInfo,
    TakeUiAction,
    QuitDaemon,
}

#[derive(Debug, Serialize, Deserialize)]
struct IpcRequest {
    token: String,
    command: IpcCommand,
}

#[derive(Debug, Serialize, Deserialize)]
struct IpcResponse {
    ok: bool,
    data: serde_json::Value,
    error: Option<String>,
}

pub fn generate_session_token() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id() as u128;
    format!("{:032x}", nanos ^ (pid.wrapping_mul(0x9E37_79B9_7F4A_7C15)))
}

/// Starts a lightweight stdlib loopback JSON-RPC server on `127.0.0.1:0` (zero Tokio overhead).
pub fn spawn_ipc_server<F>(token: String, handler: F) -> Result<u16, String>
where
    F: Fn(IpcCommand) -> Result<serde_json::Value, String> + Send + Sync + 'static,
{
    let listener =
        TcpListener::bind("127.0.0.1:0").map_err(|e| format!("IPC bind failed: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("IPC local_addr failed: {e}"))?
        .port();

    let handler = Arc::new(handler);
    std::thread::Builder::new()
        .name("flowbar-ipc".to_string())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let tok = token.clone();
                let h = handler.clone();
                let _ = std::thread::spawn(move || handle_client(stream, &tok, &*h));
            }
        })
        .map_err(|e| format!("IPC thread spawn failed: {e}"))?;

    Ok(port)
}

fn handle_client<F>(mut stream: TcpStream, expected_token: &str, handler: &F)
where
    F: Fn(IpcCommand) -> Result<serde_json::Value, String>,
{
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));

    let mut line = String::new();
    {
        let mut reader = BufReader::new(&stream);
        if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
            return;
        }
    }

    let resp = match serde_json::from_str::<IpcRequest>(&line) {
        Ok(req) if req.token == expected_token => match handler(req.command) {
            Ok(data) => IpcResponse {
                ok: true,
                data,
                error: None,
            },
            Err(err) => IpcResponse {
                ok: false,
                data: serde_json::Value::Null,
                error: Some(err),
            },
        },
        Ok(_) => IpcResponse {
            ok: false,
            data: serde_json::Value::Null,
            error: Some("unauthorized".to_string()),
        },
        Err(e) => IpcResponse {
            ok: false,
            data: serde_json::Value::Null,
            error: Some(format!("bad request: {e}")),
        },
    };

    if let Ok(mut out) = serde_json::to_string(&resp) {
        out.push('\n');
        let _ = stream.write_all(out.as_bytes());
        let _ = stream.flush();
    }
}

/// Client used by the ephemeral `--ui` Tauri process to communicate with the Win32 daemon.
#[derive(Debug, Clone)]
pub struct IpcClient {
    pub port: u16,
    pub token: String,
}

impl IpcClient {
    pub fn call<T: serde::de::DeserializeOwned>(&self, command: IpcCommand) -> Result<T, String> {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port))
            .map_err(|e| format!("无法连接到后台监控服务: {e}"))?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));

        let req = IpcRequest {
            token: self.token.clone(),
            command,
        };
        let mut payload = serde_json::to_string(&req).map_err(|e| e.to_string())?;
        payload.push('\n');
        stream
            .write_all(payload.as_bytes())
            .map_err(|e| format!("IPC 发送失败: {e}"))?;
        let _ = stream.flush();

        let mut line = String::new();
        let mut reader = BufReader::new(&stream);
        reader
            .read_line(&mut line)
            .map_err(|e| format!("IPC 读取失败: {e}"))?;

        let resp: IpcResponse =
            serde_json::from_str(&line).map_err(|e| format!("IPC 响应解析失败: {e}"))?;
        if resp.ok {
            serde_json::from_value(resp.data).map_err(|e| format!("IPC 数据反序列化失败: {e}"))
        } else {
            Err(resp.error.unwrap_or_else(|| "未知 IPC 错误".to_string()))
        }
    }

    pub fn get_traffic_summary(&self, days: i64) -> Result<TrafficSummary, String> {
        self.call(IpcCommand::GetTrafficSummary(days))
    }
}
