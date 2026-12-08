#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ports;

use clap::Parser;
use ports::{collect_listening_ports, format_bytes, kill_pid, PortEntry};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::thread;
use std::time::Duration;
use sysinfo::System;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use wry::WebViewBuilder;

const HTML: &str = include_str!("dashboard.html");
const MAX_HISTORY: usize = 60;

#[derive(Parser, Debug)]
#[command(
    name = "pulss",
    version,
    about = "Minimal native Rust desktop dashboard for live CPU/RAM and open localhost dev ports"
)]
struct Cli {
    /// Print all listening ports once and exit (non-interactive)
    #[arg(short, long)]
    list: bool,

    /// Show only likely developer/user ports (used with --list)
    #[arg(short, long)]
    dev: bool,

    /// Immediately kill the process listening on a given port and exit
    #[arg(short, long, value_name = "PORT")]
    kill: Option<u16>,
}

#[derive(Serialize)]
struct DashboardSnapshot {
    hostname: String,
    cpu_usage: f32,
    cpu_cores: usize,
    cpu_history: Vec<u64>,
    mem_used_label: String,
    mem_total_label: String,
    mem_pct: f64,
    ports: Vec<PortEntry>,
}

#[derive(Deserialize)]
struct IpcMessage {
    action: String,
    pid: Option<u32>,
    port: Option<u16>,
}

enum UserEvent {
    Tick,
    Ipc(String),
}

fn main() {
    let cli = Cli::parse();

    if let Some(target_port) = cli.kill {
        let mut sys = System::new_all();
        let entries = collect_listening_ports(&mut sys);
        let matches: Vec<_> = entries.into_iter().filter(|e| e.port == target_port).collect();
        if matches.is_empty() {
            eprintln!("No listening process found on port :{target_port}");
            std::process::exit(1);
        }
        for entry in matches {
            match kill_pid(&mut sys, entry.pid) {
                Ok(msg) => println!("{msg} (:{})", entry.port),
                Err(err) => {
                    eprintln!("{err}");
                    std::process::exit(1);
                }
            }
        }
        return;
    }

    if cli.list {
        let mut sys = System::new_all();
        let mut entries = collect_listening_ports(&mut sys);
        if cli.dev {
            entries.retain(|e| e.is_dev_port);
        }
        println!(
            "{:<8} {:<6} {:<16} {:<8} {:<22} {:>10}",
            "PORT", "PROTO", "BIND", "PID", "PROCESS", "RAM"
        );
        for e in entries {
            println!(
                ":{:<7} {:<6} {:<16} {:<8} {:<22} {:>10}",
                e.port, e.protocol, e.address, e.pid, e.process_name, e.memory_label
            );
        }
        return;
    }

    run_desktop_app();
}

fn build_snapshot(sys: &mut System, hostname: &str, cpu_history: &mut VecDeque<u64>) -> DashboardSnapshot {
    sys.refresh_cpu_usage();
    sys.refresh_memory();

    let cpu_usage = sys.global_cpu_usage();
    if cpu_history.len() >= MAX_HISTORY {
        cpu_history.pop_front();
    }
    cpu_history.push_back(cpu_usage.round() as u64);

    let mem_used = sys.used_memory();
    let mem_total = sys.total_memory().max(1);
    let mem_pct = (mem_used as f64 / mem_total as f64) * 100.0;
    let ports = collect_listening_ports(sys);

    DashboardSnapshot {
        hostname: hostname.to_string(),
        cpu_usage,
        cpu_cores: sys.cpus().len().max(1),
        cpu_history: cpu_history.iter().copied().collect(),
        mem_used_label: format_bytes(mem_used),
        mem_total_label: format_bytes(mem_total),
        mem_pct,
        ports,
    }
}

fn run_desktop_app() {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("Pulss — Live Ports & System Monitor")
        .with_inner_size(LogicalSize::new(1040.0, 680.0))
        .with_min_inner_size(LogicalSize::new(760.0, 520.0))
        .build(&event_loop)
        .expect("failed to create window");

    let ipc_proxy = event_loop.create_proxy();
    let webview = WebViewBuilder::new()
        .with_html(HTML)
        .with_ipc_handler(move |req| {
            let _ = ipc_proxy.send_event(UserEvent::Ipc(req.body().to_string()));
        })
        .build(&window)
        .expect("failed to create webview");

    // 1-second background ticker
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(1));
        if proxy.send_event(UserEvent::Tick).is_err() {
            break;
        }
    });

    let mut sys = System::new_all();
    sys.refresh_all();
    let hostname = System::host_name().unwrap_or_else(|| "localhost".to_string());
    let mut cpu_history = VecDeque::from(vec![0u64; MAX_HISTORY]);

    let push_update = move |sys: &mut System, history: &mut VecDeque<u64>, wv: &wry::WebView| {
        let snap = build_snapshot(sys, &hostname, history);
        if let Ok(json) = serde_json::to_string(&snap) {
            let _ = wv.evaluate_script(&format!("window.__pulssUpdate({json});"));
        }
    };

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control_flow = ControlFlow::Exit,

            Event::UserEvent(UserEvent::Tick) => {
                push_update(&mut sys, &mut cpu_history, &webview);
            }

            Event::UserEvent(UserEvent::Ipc(body)) => {
                if let Ok(msg) = serde_json::from_str::<IpcMessage>(&body) {
                    match msg.action.as_str() {
                        "ready" | "refresh" => {
                            push_update(&mut sys, &mut cpu_history, &webview);
                        }
                        "kill" => {
                            if let Some(pid) = msg.pid {
                                let port_str = msg
                                    .port
                                    .map(|p| format!(" (:{p})"))
                                    .unwrap_or_default();
                                match kill_pid(&mut sys, pid) {
                                    Ok(ok) => {
                                        let text = serde_json::to_string(&format!("{ok}{port_str}"))
                                            .unwrap_or_else(|_| "\"Killed\"".to_string());
                                        let _ = webview.evaluate_script(&format!(
                                            "window.__pulssToast({text}, false);"
                                        ));
                                        push_update(&mut sys, &mut cpu_history, &webview);
                                    }
                                    Err(err) => {
                                        let text = serde_json::to_string(&err)
                                            .unwrap_or_else(|_| "\"Kill failed\"".to_string());
                                        let _ = webview.evaluate_script(&format!(
                                            "window.__pulssToast({text}, true);"
                                        ));
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    });
}
