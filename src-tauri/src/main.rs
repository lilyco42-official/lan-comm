use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::net::TcpListener;
use tokio::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostInfo {
    pub ip: String,
    pub hostname: String,
    pub status: String,
    pub port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub from: String,
    pub to: String,
    pub content: String,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanResult {
    pub hosts: Vec<HostInfo>,
    pub local_ip: String,
}

pub struct AppState {
    pub messages: Arc<Mutex<Vec<Message>>>,
    pub udp_socket: Arc<Mutex<Option<UdpSocket>>>,
    pub tcp_port: Arc<Mutex<u16>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            messages: Arc::new(Mutex::new(Vec::new())),
            udp_socket: Arc::new(Mutex::new(None)),
            tcp_port: Arc::new(Mutex::new(0)),
        }
    }
}

fn get_local_ip() -> Option<String> {
    local_ip_address::local_ip()
        .ok()
        .map(|ip| ip.to_string())
}

fn get_local_network() -> Option<(String, String)> {
    let local_ip = get_local_ip()?;
    let parts: Vec<&str> = local_ip.split('.').collect();
    if parts.len() == 4 {
        let network = format!("{}.{}.{}", parts[0], parts[1], parts[2]);
        Some((local_ip, network))
    } else {
        None
    }
}

#[tauri::command]
async fn scan_hosts() -> Result<ScanResult, String> {
    let (local_ip, network_prefix) = get_local_network()
        .ok_or("Failed to get local network")?;

    let mut hosts: Vec<HostInfo> = Vec::new();
    let mut handles = Vec::new();

    for i in 1..=254 {
        let ip = format!("{}.{}", network_prefix, i);
        let ip_clone = ip.clone();
        
        let handle = tokio::spawn(async move {
            let addr_str = format!("{}:80", ip_clone);
            if let Ok(addr) = addr_str.parse::<SocketAddr>() {
                let connect = tokio::time::timeout(
                    Duration::from_millis(200),
                    tokio::net::TcpStream::connect(addr)
                ).await;
                
                if connect.is_ok() {
                    return Some(HostInfo {
                        ip: ip_clone,
                        hostname: String::new(),
                        status: "Online".to_string(),
                        port: 80,
                    });
                }
            }
            None
        });
        handles.push(handle);
    }

    for handle in handles {
        if let Ok(Some(host)) = handle.await {
            hosts.push(host);
        }
    }

    hosts.sort_by(|a, b| a.ip.cmp(&b.ip));

    Ok(ScanResult {
        hosts,
        local_ip,
    })
}

#[tauri::command]
async fn get_local_info() -> Result<HashMap<String, String>, String> {
    let local_ip = get_local_ip().ok_or("Failed to get local IP")?;
    let hostname = hostname::get()
        .map(|h| h.to_string_lossy().to_string())
        .unwrap_or_else(|_| "Unknown".to_string());

    let mut info = HashMap::new();
    info.insert("ip".to_string(), local_ip);
    info.insert("hostname".to_string(), hostname);

    Ok(info)
}

#[tauri::command]
async fn start_udp_server(port: u16, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let addr = format!("0.0.0.0:{}", port);
    let socket = UdpSocket::bind(&addr)
        .map_err(|e| format!("Failed to bind UDP socket: {}", e))?;

    let mut socket_guard = state.udp_socket.lock().await;
    *socket_guard = Some(socket);

    Ok(format!("UDP server started on port {}", port))
}

#[tauri::command]
async fn send_udp_message(
    target_ip: String,
    target_port: u16,
    message: String,
    state: tauri::State<'_, AppState>
) -> Result<(), String> {
    let socket_guard = state.udp_socket.lock().await;
    let socket = socket_guard.as_ref().ok_or("UDP socket not initialized")?;

    let addr = format!("{}:{}", target_ip, target_port);
    socket.send_to(message.as_bytes(), &addr)
        .map_err(|e| format!("Failed to send message: {}", e))?;

    Ok(())
}

#[tauri::command]
async fn get_messages(state: tauri::State<'_, AppState>) -> Result<Vec<Message>, String> {
    let messages = state.messages.lock().await;
    Ok(messages.clone())
}

#[tauri::command]
async fn start_tcp_server(port: u16, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let addr = format!("0.0.0.0:{}", port);
    let listener = TcpListener::bind(&addr)
        .await
        .map_err(|e| format!("Failed to bind TCP server: {}", e))?;

    let messages = state.messages.clone();

    tokio::spawn(async move {
        loop {
            match listener.accept().await {
                Ok((mut stream, _client_addr)) => {
                    let messages_clone = messages.clone();
                    
                    tokio::spawn(async move {
                        let mut buf = [0u8; 1024];
                        match stream.read(&mut buf).await {
                            Ok(n) => {
                                if let Ok(msg_str) = std::str::from_utf8(&buf[..n]) {
                                    if let Ok(msg) = serde_json::from_str::<Message>(msg_str) {
                                        let mut msgs = messages_clone.lock().await;
                                        msgs.push(msg);
                                    }
                                }
                            }
                            Err(_) => {}
                        }
                    });
                }
                Err(_) => continue,
            }
        }
    });

    let mut port_guard = state.tcp_port.lock().await;
    *port_guard = port;

    Ok(format!("TCP server started on port {}", port))
}

#[tauri::command]
async fn send_tcp_message(
    target_ip: String,
    target_port: u16,
    message: String,
    _state: tauri::State<'_, AppState>
) -> Result<(), String> {
    let addr = format!("{}:{}", target_ip, target_port);
    let mut stream = tokio::net::TcpStream::connect(&addr)
        .await
        .map_err(|e| format!("Failed to connect: {}", e))?;

    use tokio::io::AsyncWriteExt;
    stream.write_all(message.as_bytes())
        .await
        .map_err(|e| format!("Failed to send: {}", e))?;

    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            scan_hosts,
            get_local_info,
            start_udp_server,
            send_udp_message,
            get_messages,
            start_tcp_server,
            send_tcp_message
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
