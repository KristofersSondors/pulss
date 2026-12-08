mod app;
mod ports;
mod ui;

use app::{App, InputMode};
use clap::Parser;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ports::{collect_listening_ports, format_bytes, kill_pid};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io;
use std::time::{Duration, Instant};
use sysinfo::System;

#[derive(Parser, Debug)]
#[command(
    name = "pulss",
    version,
    about = "Minimal terminal dashboard for live CPU/RAM and open localhost dev ports"
)]
struct Cli {
    /// Start TUI pre-filtered to a port number or process name
    #[arg(short, long)]
    port: Option<String>,

    /// Show only likely developer/user ports
    #[arg(short, long)]
    dev: bool,

    /// Print all listening ports once and exit (non-interactive)
    #[arg(short, long)]
    list: bool,

    /// Immediately kill the process listening on a given port and exit
    #[arg(short, long, value_name = "PORT")]
    kill: Option<u16>,
}

fn main() -> io::Result<()> {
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
        return Ok(());
    }

    if cli.list {
        let mut sys = System::new_all();
        let mut entries = collect_listening_ports(&mut sys);
        if cli.dev {
            entries.retain(|e| e.is_dev_port);
        }
        if let Some(ref filter) = cli.port {
            let q = filter.to_ascii_lowercase();
            entries.retain(|e| {
                e.port.to_string().contains(&q)
                    || e.process_name.to_ascii_lowercase().contains(&q)
            });
        }
        println!(
            "{:<8} {:<6} {:<16} {:<8} {:<22} {:>10}",
            "PORT", "PROTO", "BIND", "PID", "PROCESS", "RAM"
        );
        for e in entries {
            println!(
                ":{:<7} {:<6} {:<16} {:<8} {:<22} {:>10}",
                e.port,
                e.protocol,
                e.address,
                e.pid,
                e.process_name,
                format_bytes(e.memory_bytes)
            );
        }
        return Ok(());
    }

    run_tui(cli.port, cli.dev)
}

fn run_tui(initial_filter: Option<String>, dev_only: bool) -> io::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new(initial_filter, dev_only);
    let tick_rate = Duration::from_millis(1000);
    let mut last_tick = Instant::now();

    let result = loop {
        terminal.draw(|f| ui::render(f, &mut app))?;

        let timeout = tick_rate.saturating_sub(last_tick.elapsed());
        if event::poll(timeout)? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    handle_key(&mut app, key.code, key.modifiers);
                }
            }
        }

        if last_tick.elapsed() >= tick_rate {
            app.refresh();
            last_tick = Instant::now();
        }

        if app.should_quit {
            break Ok(());
        }
    };

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    result
}

fn handle_key(app: &mut App, code: KeyCode, modifiers: KeyModifiers) {
    if modifiers.contains(KeyModifiers::CONTROL) && code == KeyCode::Char('c') {
        app.should_quit = true;
        return;
    }

    match app.input_mode {
        InputMode::Search => match code {
            KeyCode::Enter => {
                app.input_mode = InputMode::Normal;
            }
            KeyCode::Esc => {
                app.search_query.clear();
                app.input_mode = InputMode::Normal;
                app.apply_filters();
            }
            KeyCode::Backspace => {
                app.search_query.pop();
                app.apply_filters();
            }
            KeyCode::Char(c) => {
                app.search_query.push(c);
                app.apply_filters();
            }
            _ => {}
        },
        InputMode::ConfirmKill => match code {
            KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                app.confirm_kill();
            }
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                app.input_mode = InputMode::Normal;
            }
            _ => {}
        },
        InputMode::Normal => match code {
            KeyCode::Char('q') => app.should_quit = true,
            KeyCode::Esc => {
                if !app.search_query.is_empty() {
                    app.search_query.clear();
                    app.apply_filters();
                } else {
                    app.should_quit = true;
                }
            }
            KeyCode::Down | KeyCode::Char('j') => app.select_next(),
            KeyCode::Up => app.select_prev(),
            KeyCode::Char('k') => app.request_kill(),
            KeyCode::Char('/') => app.input_mode = InputMode::Search,
            KeyCode::Char('d') => app.toggle_dev_only(),
            KeyCode::Char('s') => app.cycle_sort(),
            KeyCode::Char('r') => app.refresh(),
            _ => {}
        },
    }
}
