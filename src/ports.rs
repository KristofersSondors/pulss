use netstat2::{
    get_sockets_info, AddressFamilyFlags, ProtocolFlags, ProtocolSocketInfo, TcpState,
};
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PortEntry {
    pub port: u16,
    pub protocol: &'static str,
    pub address: String,
    pub pid: u32,
    pub process_name: String,
    pub cpu_percent: f32,
    pub memory_bytes: u64,
    pub memory_label: String,
    pub command: String,
    pub is_dev_port: bool,
}

const COMMON_DEV_PORTS: &[u16] = &[
    3000, 3001, 3002, 3306, 4000, 4200, 4321, 5000, 5001, 5173, 5174, 5432, 5500, 6379, 8000,
    8001, 8080, 8081, 8443, 8787, 8888, 9000, 9090, 9229, 27017,
];

const DEV_PROCESS_HINTS: &[&str] = &[
    "node", "bun", "deno", "python", "python3", "uvicorn", "gunicorn", "ruby", "cargo", "go",
    "java", "dotnet", "php", "vite", "next", "esbuild", "postgres", "redis", "mongod", "mysql",
    "nginx", "caddy", "docker", "code", "electron",
];

pub fn is_likely_dev_port(port: u16, process_name: &str) -> bool {
    if COMMON_DEV_PORTS.contains(&port) {
        return true;
    }
    let lower = process_name.to_ascii_lowercase();
    if DEV_PROCESS_HINTS.iter().any(|hint| lower.contains(hint)) {
        return true;
    }
    (3000..=9999).contains(&port)
}

pub fn collect_listening_ports(sys: &mut System) -> Vec<PortEntry> {
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory()
            .with_cmd(sysinfo::UpdateKind::OnlyIfNotSet),
    );

    let af_flags = AddressFamilyFlags::IPV4 | AddressFamilyFlags::IPV6;
    let proto_flags = ProtocolFlags::TCP | ProtocolFlags::UDP;

    let sockets = match get_sockets_info(af_flags, proto_flags) {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };

    let mut seen: HashSet<(u16, &'static str, u32)> = HashSet::new();
    let mut grouped: BTreeMap<(u16, &'static str, u32), PortEntry> = BTreeMap::new();

    for si in sockets {
        let (protocol, local_port, local_addr, is_listening) = match si.protocol_socket_info {
            ProtocolSocketInfo::Tcp(tcp) => (
                "TCP",
                tcp.local_port,
                tcp.local_addr.to_string(),
                tcp.state == TcpState::Listen,
            ),
            ProtocolSocketInfo::Udp(udp) => (
                "UDP",
                udp.local_port,
                udp.local_addr.to_string(),
                udp.local_port >= 1024,
            ),
        };

        if !is_listening || local_port == 0 {
            continue;
        }

        let pids = if si.associated_pids.is_empty() {
            vec![0]
        } else {
            si.associated_pids
        };

        for pid in pids {
            let key = (local_port, protocol, pid);
            if !seen.insert(key) {
                continue;
            }

            let (process_name, cpu_percent, memory_bytes, command) =
                if let Some(proc_info) = sys.process(Pid::from_u32(pid)) {
                    let name = proc_info.name().to_string_lossy().into_owned();
                    let cmd = proc_info
                        .cmd()
                        .iter()
                        .map(|s| s.to_string_lossy())
                        .collect::<Vec<_>>()
                        .join(" ");
                    let display_cmd = if cmd.is_empty() { name.clone() } else { cmd };
                    (
                        name,
                        proc_info.cpu_usage(),
                        proc_info.memory(),
                        display_cmd,
                    )
                } else {
                    (
                        if pid == 0 {
                            "System".to_string()
                        } else {
                            format!("pid:{pid}")
                        },
                        0.0,
                        0,
                        String::new(),
                    )
                };

            let is_dev_port = is_likely_dev_port(local_port, &process_name);

            grouped.insert(
                key,
                PortEntry {
                    port: local_port,
                    protocol,
                    address: format_bind_addr(&local_addr),
                    pid,
                    process_name,
                    cpu_percent,
                    memory_bytes,
                    memory_label: format_bytes(memory_bytes),
                    command,
                    is_dev_port,
                },
            );
        }
    }

    let mut entries: Vec<PortEntry> = grouped.into_values().collect();
    entries.sort_by(|a, b| {
        b.is_dev_port
            .cmp(&a.is_dev_port)
            .then_with(|| a.port.cmp(&b.port))
            .then_with(|| a.pid.cmp(&b.pid))
    });
    entries
}

pub fn format_bind_addr(addr: &str) -> String {
    match addr {
        "0.0.0.0" => "*".to_string(),
        "::" => "* (v6)".to_string(),
        "::1" => "localhost (v6)".to_string(),
        "127.0.0.1" => "localhost".to_string(),
        other => other.to_string(),
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub fn kill_pid(sys: &mut System, pid: u32) -> Result<String, String> {
    if pid == 0 {
        return Err("Cannot kill System PID 0".to_string());
    }
    sys.refresh_processes(ProcessesToUpdate::Some(&[Pid::from_u32(pid)]), true);
    let Some(process) = sys.process(Pid::from_u32(pid)) else {
        return Err(format!("Process PID {pid} is no longer running"));
    };
    let name = process.name().to_string_lossy().into_owned();
    if process.kill() {
        Ok(format!("Killed {name} (PID {pid})"))
    } else {
        Err(format!(
            "Permission denied killing {name} (PID {pid}) — try running as Administrator"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_common_dev_ports_and_processes() {
        assert!(is_likely_dev_port(3000, "unknown"));
        assert!(is_likely_dev_port(5173, "vite"));
        assert!(is_likely_dev_port(5432, "postgres"));
        assert!(is_likely_dev_port(443, "node.exe"));
        assert!(!is_likely_dev_port(135, "svchost.exe"));
    }

    #[test]
    fn formats_bind_addresses_cleanly() {
        assert_eq!(format_bind_addr("127.0.0.1"), "localhost");
        assert_eq!(format_bind_addr("0.0.0.0"), "*");
        assert_eq!(format_bind_addr("::1"), "localhost (v6)");
        assert_eq!(format_bind_addr("192.168.1.5"), "192.168.1.5");
    }

    #[test]
    fn formats_byte_sizes() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2 KB");
        assert_eq!(format_bytes(15 * 1024 * 1024), "15.0 MB");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.0 GB");
    }
}
