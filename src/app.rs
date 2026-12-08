use crate::ports::{collect_listening_ports, kill_pid, PortEntry};
use ratatui::widgets::TableState;
use std::collections::VecDeque;
use std::time::Instant;
use sysinfo::System;

const MAX_HISTORY: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    Port,
    Cpu,
    Memory,
    Pid,
}

impl SortBy {
    pub fn next(self) -> Self {
        match self {
            SortBy::Port => SortBy::Cpu,
            SortBy::Cpu => SortBy::Memory,
            SortBy::Memory => SortBy::Pid,
            SortBy::Pid => SortBy::Port,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SortBy::Port => "PORT",
            SortBy::Cpu => "CPU",
            SortBy::Memory => "RAM",
            SortBy::Pid => "PID",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    Search,
    ConfirmKill,
}

pub struct App {
    pub sys: System,
    pub hostname: String,
    pub cpu_usage: f32,
    pub cpu_cores: usize,
    pub cpu_history: VecDeque<u64>,
    pub mem_used: u64,
    pub mem_total: u64,
    pub all_ports: Vec<PortEntry>,
    pub filtered_ports: Vec<PortEntry>,
    pub table_state: TableState,
    pub input_mode: InputMode,
    pub search_query: String,
    pub dev_only: bool,
    pub sort_by: SortBy,
    pub status_message: Option<(String, bool, Instant)>,
    pub should_quit: bool,
}

impl App {
    pub fn new(initial_filter: Option<String>, dev_only: bool) -> Self {
        let mut sys = System::new_all();
        sys.refresh_all();
        let cpu_cores = sys.cpus().len().max(1);
        let hostname = System::host_name().unwrap_or_else(|| "localhost".to_string());

        let mut app = Self {
            sys,
            hostname,
            cpu_usage: 0.0,
            cpu_cores,
            cpu_history: VecDeque::from(vec![0; MAX_HISTORY]),
            mem_used: 0,
            mem_total: 1,
            all_ports: Vec::new(),
            filtered_ports: Vec::new(),
            table_state: TableState::default(),
            input_mode: InputMode::Normal,
            search_query: initial_filter.unwrap_or_default(),
            dev_only,
            sort_by: SortBy::Port,
            status_message: None,
            should_quit: false,
        };
        app.refresh();
        app
    }

    pub fn refresh(&mut self) {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();

        self.cpu_usage = self.sys.global_cpu_usage();
        if self.cpu_history.len() >= MAX_HISTORY {
            self.cpu_history.pop_front();
        }
        self.cpu_history.push_back(self.cpu_usage.round() as u64);

        self.mem_used = self.sys.used_memory();
        self.mem_total = self.sys.total_memory().max(1);

        self.all_ports = collect_listening_ports(&mut self.sys);
        self.apply_filters();

        // Clear stale status toast after 4 seconds
        if let Some((_, _, at)) = self.status_message {
            if at.elapsed().as_secs() >= 4 {
                self.status_message = None;
            }
        }
    }

    pub fn apply_filters(&mut self) {
        let query = self.search_query.trim().to_ascii_lowercase();
        let mut items: Vec<PortEntry> = self
            .all_ports
            .iter()
            .filter(|entry| {
                if self.dev_only && !entry.is_dev_port {
                    return false;
                }
                if query.is_empty() {
                    return true;
                }
                entry.port.to_string().contains(&query)
                    || entry.pid.to_string().contains(&query)
                    || entry.process_name.to_ascii_lowercase().contains(&query)
                    || entry.command.to_ascii_lowercase().contains(&query)
                    || entry.address.to_ascii_lowercase().contains(&query)
            })
            .cloned()
            .collect();

        match self.sort_by {
            SortBy::Port => items.sort_by(|a, b| {
                b.is_dev_port
                    .cmp(&a.is_dev_port)
                    .then_with(|| a.port.cmp(&b.port))
                    .then_with(|| a.pid.cmp(&b.pid))
            }),
            SortBy::Cpu => items.sort_by(|a, b| {
                b.cpu_percent
                    .total_cmp(&a.cpu_percent)
                    .then_with(|| a.port.cmp(&b.port))
            }),
            SortBy::Memory => items.sort_by(|a, b| {
                b.memory_bytes
                    .cmp(&a.memory_bytes)
                    .then_with(|| a.port.cmp(&b.port))
            }),
            SortBy::Pid => items.sort_by(|a, b| a.pid.cmp(&b.pid).then_with(|| a.port.cmp(&b.port))),
        }

        self.filtered_ports = items;
        if self.filtered_ports.is_empty() {
            self.table_state.select(None);
        } else {
            let selected = self
                .table_state
                .selected()
                .unwrap_or(0)
                .min(self.filtered_ports.len() - 1);
            self.table_state.select(Some(selected));
        }
    }

    pub fn selected_entry(&self) -> Option<&PortEntry> {
        self.table_state
            .selected()
            .and_then(|i| self.filtered_ports.get(i))
    }

    pub fn select_next(&mut self) {
        if self.filtered_ports.is_empty() {
            return;
        }
        let next = match self.table_state.selected() {
            Some(i) => (i + 1) % self.filtered_ports.len(),
            None => 0,
        };
        self.table_state.select(Some(next));
    }

    pub fn select_prev(&mut self) {
        if self.filtered_ports.is_empty() {
            return;
        }
        let prev = match self.table_state.selected() {
            Some(0) | None => self.filtered_ports.len() - 1,
            Some(i) => i - 1,
        };
        self.table_state.select(Some(prev));
    }

    pub fn toggle_dev_only(&mut self) {
        self.dev_only = !self.dev_only;
        self.apply_filters();
    }

    pub fn cycle_sort(&mut self) {
        self.sort_by = self.sort_by.next();
        self.apply_filters();
    }

    pub fn request_kill(&mut self) {
        if self.selected_entry().is_some() {
            self.input_mode = InputMode::ConfirmKill;
        }
    }

    pub fn confirm_kill(&mut self) {
        self.input_mode = InputMode::Normal;
        let Some(entry) = self.selected_entry().cloned() else {
            return;
        };
        match kill_pid(&mut self.sys, entry.pid) {
            Ok(msg) => {
                self.status_message = Some((format!("{msg} (:{})", entry.port), false, Instant::now()));
                self.refresh();
            }
            Err(err) => {
                self.status_message = Some((err, true, Instant::now()));
            }
        }
    }
}
