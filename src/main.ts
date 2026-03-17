import { invoke } from "@tauri-apps/api/core";

interface HostInfo {
  ip: string;
  hostname: string;
  status: string;
  port: number;
}

interface ScanResult {
  hosts: HostInfo[];
  local_ip: string;
}

interface Message {
  from: string;
  to: string;
  content: string;
  timestamp: number;
}

interface LocalInfo {
  ip: string;
  hostname: string;
}

let localInfo: LocalInfo | null = null;
let messages: Message[] = [];

async function initLocalInfo() {
  try {
    localInfo = await invoke<LocalInfo>("get_local_info");
    document.getElementById("localIp")!.textContent = `IP: ${localInfo.ip}`;
    document.getElementById("hostname")!.textContent = `Hostname: ${localInfo.hostname}`;
  } catch (e) {
    console.error("Failed to get local info:", e);
  }
}

async function scanHosts() {
  const scanBtn = document.getElementById("scanBtn") as HTMLButtonElement;
  const scanStatus = document.getElementById("scanStatus")!;
  const hostList = document.getElementById("hostList")!;

  scanBtn.disabled = true;
  scanStatus.textContent = "Scanning...";
  hostList.innerHTML = '<div class="loading">Scanning network...</div>';

  try {
    const result = await invoke<ScanResult>("scan_hosts");
    
    if (result.hosts.length === 0) {
      hostList.innerHTML = '<div class="loading">No hosts found</div>';
    } else {
      hostList.innerHTML = result.hosts
        .map(
          (host) => `
        <div class="host-item">
          <span class="host-ip">${host.ip}</span>
          <span class="host-status online">${host.status}</span>
        </div>
      `
        )
        .join("");
    }
    scanStatus.textContent = `Found ${result.hosts.length} hosts`;
  } catch (e) {
    console.error("Scan failed:", e);
    hostList.innerHTML = `<div class="loading">Scan failed: ${e}</div>`;
    scanStatus.textContent = "Scan failed";
  }

  scanBtn.disabled = false;
}

async function startServer() {
  const myPort = parseInt((document.getElementById("myPort") as HTMLInputElement).value);
  const startBtn = document.getElementById("startServerBtn") as HTMLButtonElement;

  startBtn.disabled = true;
  startBtn.textContent = "Starting...";

  try {
    await invoke("start_tcp_server", { port: myPort });
    startBtn.textContent = "Server Running";
    alert(`Server started on port ${myPort}`);
  } catch (e) {
    console.error("Failed to start server:", e);
    alert(`Failed to start server: ${e}`);
    startBtn.disabled = false;
    startBtn.textContent = "Start Server";
  }
}

async function sendMessage() {
  const targetIp = (document.getElementById("targetIp") as HTMLInputElement).value;
  const targetPort = parseInt((document.getElementById("targetPort") as HTMLInputElement).value);
  const messageInput = document.getElementById("messageInput") as HTMLTextAreaElement;
  const content = messageInput.value.trim();

  if (!targetIp || !targetPort || !content) {
    alert("Please fill in all fields");
    return;
  }

  if (!localInfo) {
    alert("Local info not available");
    return;
  }

  const message: Message = {
    from: localInfo.ip,
    to: targetIp,
    content: content,
    timestamp: Date.now(),
  };

  try {
    await invoke("send_tcp_message", {
      targetIp,
      targetPort,
      message: JSON.stringify(message),
    });
    messageInput.value = "";
    alert("Message sent!");
  } catch (e) {
    console.error("Failed to send message:", e);
    alert(`Failed to send message: ${e}`);
  }
}

async function refreshMessages() {
  try {
    messages = await invoke<Message[]>("get_messages");
    const messagesList = document.getElementById("messagesList")!;

    if (messages.length === 0) {
      messagesList.innerHTML = '<div class="loading">No messages yet</div>';
    } else {
      messagesList.innerHTML = messages
        .map(
          (msg) => `
        <div class="message-item">
          <span class="message-from">${msg.from}</span>
          <span class="message-time">${new Date(msg.timestamp).toLocaleTimeString()}</span>
          <div class="message-content">${msg.content}</div>
        </div>
      `
        )
        .join("");
    }
  } catch (e) {
    console.error("Failed to get messages:", e);
  }
}

function setupTabs() {
  const tabs = document.querySelectorAll(".tab");
  const scanPanel = document.getElementById("scanPanel")!;
  const chatPanel = document.getElementById("chatPanel")!;

  tabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      tabs.forEach((t) => t.classList.remove("active"));
      tab.classList.add("active");

      const tabName = tab.getAttribute("data-tab");
      if (tabName === "scan") {
        scanPanel.style.display = "block";
        chatPanel.style.display = "none";
      } else {
        scanPanel.style.display = "none";
        chatPanel.style.display = "block";
        refreshMessages();
      }
    });
  });
}

document.getElementById("scanBtn")!.addEventListener("click", scanHosts);
document.getElementById("startServerBtn")!.addEventListener("click", startServer);
document.getElementById("sendBtn")!.addEventListener("click", sendMessage);
document.getElementById("refreshBtn")!.addEventListener("click", refreshMessages);

setupTabs();
initLocalInfo();
