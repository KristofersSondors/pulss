use crate::app::{App, InputMode};
use crate::ports::format_bytes;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Clear, Gauge, Paragraph, Row, Sparkline, Table},
    Frame,
};

const BG: Color = Color::Rgb(10, 10, 13);
const PANEL_BG: Color = Color::Rgb(17, 17, 22);
const BORDER: Color = Color::Rgb(42, 42, 54);
const ACCENT: Color = Color::Rgb(52, 211, 153); // Emerald
const CYAN: Color = Color::Rgb(56, 189, 248);
const AMBER: Color = Color::Rgb(251, 191, 36);
const RED: Color = Color::Rgb(248, 113, 113);
const TEXT: Color = Color::Rgb(236, 236, 241);
const MUTED: Color = Color::Rgb(128, 128, 146);

pub fn render(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    frame.render_widget(Block::default().style(Style::default().bg(BG)), area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Length(3), // Header
            Constraint::Length(5), // CPU + RAM strip
            Constraint::Min(8),    // Ports table
            Constraint::Length(3), // Selected command + status
            Constraint::Length(1), // Keybindings footer
        ])
        .split(area);

    render_header(frame, app, chunks[0]);
    render_metrics(frame, app, chunks[1]);
    render_ports_table(frame, app, chunks[2]);
    render_detail_bar(frame, app, chunks[3]);
    render_footer(frame, app, chunks[4]);

    if app.input_mode == InputMode::ConfirmKill {
        render_kill_modal(frame, app, area);
    }
}

fn render_header(frame: &mut Frame, app: &App, area: Rect) {
    let mode_badge = if app.dev_only {
        Span::styled(
            " DEV PORTS ",
            Style::default()
                .fg(BG)
                .bg(ACCENT)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            " ALL PORTS ",
            Style::default()
                .fg(TEXT)
                .bg(Color::Rgb(38, 38, 48))
                .add_modifier(Modifier::BOLD),
        )
    };

    let sort_badge = Span::styled(
        format!(" SORT: {} ", app.sort_by.label()),
        Style::default().fg(CYAN).bg(Color::Rgb(24, 34, 46)),
    );

    let title = Line::from(vec![
        Span::styled(" ● ", Style::default().fg(ACCENT)),
        Span::styled(
            "PULSS",
            Style::default().fg(TEXT).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("  v{}  ·  {}  ", env!("CARGO_PKG_VERSION"), app.hostname),
            Style::default().fg(MUTED),
        ),
        mode_badge,
        Span::raw(" "),
        sort_badge,
        Span::styled(
            format!("   {} listening", app.filtered_ports.len()),
            Style::default().fg(MUTED),
        ),
    ]);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BORDER))
        .style(Style::default().bg(PANEL_BG));

    frame.render_widget(Paragraph::new(title).block(block), area);
}

fn render_metrics(frame: &mut Frame, app: &App, area: Rect) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
        .split(area);

    // CPU Sparkline
    let cpu_color = if app.cpu_usage > 85.0 {
        RED
    } else if app.cpu_usage > 60.0 {
        AMBER
    } else {
        ACCENT
    };
    let cpu_data: Vec<u64> = app.cpu_history.iter().copied().collect();
    let cpu_block = Block::default()
        .title(Line::from(vec![
            Span::styled(" CPU ", Style::default().fg(MUTED)),
            Span::styled(
                format!("{:.1}% ", app.cpu_usage),
                Style::default().fg(cpu_color).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("({} cores) ", app.cpu_cores),
                Style::default().fg(MUTED),
            ),
        ]))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BORDER))
        .style(Style::default().bg(PANEL_BG));

    let sparkline = Sparkline::default()
        .block(cpu_block)
        .data(&cpu_data)
        .max(100)
        .style(Style::default().fg(cpu_color));
    frame.render_widget(sparkline, cols[0]);

    // Memory Gauge
    let mem_ratio = (app.mem_used as f64 / app.mem_total as f64).clamp(0.0, 1.0);
    let mem_pct = mem_ratio * 100.0;
    let mem_color = if mem_pct > 85.0 {
        RED
    } else if mem_pct > 65.0 {
        AMBER
    } else {
        CYAN
    };

    let mem_block = Block::default()
        .title(Line::from(vec![
            Span::styled(" MEMORY ", Style::default().fg(MUTED)),
            Span::styled(
                format!(
                    "{} / {} ",
                    format_bytes(app.mem_used),
                    format_bytes(app.mem_total)
                ),
                Style::default().fg(TEXT).add_modifier(Modifier::BOLD),
            ),
        ]))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BORDER))
        .style(Style::default().bg(PANEL_BG));

    let gauge = Gauge::default()
        .block(mem_block)
        .gauge_style(Style::default().fg(mem_color).bg(Color::Rgb(28, 28, 36)))
        .ratio(mem_ratio)
        .label(Span::styled(
            format!("{mem_pct:.1}%"),
            Style::default().fg(TEXT).add_modifier(Modifier::BOLD),
        ));
    frame.render_widget(gauge, cols[1]);
}

fn render_ports_table(frame: &mut Frame, app: &mut App, area: Rect) {
    let header_cells = ["PORT", "PROTO", "BIND", "PID", "PROCESS", "CPU", "RAM"]
        .into_iter()
        .map(|h| {
            Cell::from(h).style(
                Style::default()
                    .fg(MUTED)
                    .add_modifier(Modifier::BOLD),
            )
        });
    let header = Row::new(header_cells).height(1).bottom_margin(1);

    let rows: Vec<Row> = app
        .filtered_ports
        .iter()
        .map(|entry| {
            let port_style = if entry.is_dev_port {
                Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(TEXT)
            };
            let proto_style = if entry.protocol == "TCP" {
                Style::default().fg(CYAN)
            } else {
                Style::default().fg(AMBER)
            };
            Row::new(vec![
                Cell::from(format!(":{}", entry.port)).style(port_style),
                Cell::from(entry.protocol).style(proto_style),
                Cell::from(entry.address.as_str()).style(Style::default().fg(MUTED)),
                Cell::from(entry.pid.to_string()).style(Style::default().fg(MUTED)),
                Cell::from(entry.process_name.as_str()).style(Style::default().fg(TEXT)),
                Cell::from(format!("{:.1}%", entry.cpu_percent)).style(Style::default().fg(MUTED)),
                Cell::from(format_bytes(entry.memory_bytes)).style(Style::default().fg(MUTED)),
            ])
        })
        .collect();

    let title = if app.input_mode == InputMode::Search {
        Line::from(vec![
            Span::styled(" OPEN PORTS  ", Style::default().fg(MUTED)),
            Span::styled(
                format!(" / {}▌ ", app.search_query),
                Style::default()
                    .fg(BG)
                    .bg(CYAN)
                    .add_modifier(Modifier::BOLD),
            ),
        ])
    } else if !app.search_query.is_empty() {
        Line::from(vec![
            Span::styled(" OPEN PORTS  ", Style::default().fg(MUTED)),
            Span::styled(
                format!(" filter: \"{}\" (Esc to clear) ", app.search_query),
                Style::default().fg(CYAN),
            ),
        ])
    } else {
        Line::from(Span::styled(" OPEN PORTS ", Style::default().fg(MUTED)))
    };

    let widths = [
        Constraint::Length(9),
        Constraint::Length(7),
        Constraint::Length(16),
        Constraint::Length(9),
        Constraint::Min(20),
        Constraint::Length(8),
        Constraint::Length(11),
    ];

    let table = Table::new(rows, widths)
        .header(header)
        .block(
            Block::default()
                .title(title)
                .borders(Borders::ALL)
                .border_style(Style::default().fg(if app.input_mode == InputMode::Search {
                    CYAN
                } else {
                    BORDER
                }))
                .style(Style::default().bg(PANEL_BG)),
        )
        .row_highlight_style(
            Style::default()
                .bg(Color::Rgb(30, 34, 46))
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▸ ");

    frame.render_stateful_widget(table, area, &mut app.table_state);
}

fn render_detail_bar(frame: &mut Frame, app: &App, area: Rect) {
    let content = if let Some((msg, is_err, _)) = &app.status_message {
        Line::from(vec![
            Span::styled(
                if *is_err { " ✗ " } else { " ✓ " },
                Style::default()
                    .fg(if *is_err { RED } else { ACCENT })
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(msg.as_str(), Style::default().fg(TEXT)),
        ])
    } else if let Some(entry) = app.selected_entry() {
        Line::from(vec![
            Span::styled(" CMD ", Style::default().fg(MUTED)),
            Span::styled(
                if entry.command.is_empty() {
                    entry.process_name.as_str()
                } else {
                    entry.command.as_str()
                },
                Style::default().fg(TEXT),
            ),
        ])
    } else {
        Line::from(Span::styled(
            " No matching listening ports found.",
            Style::default().fg(MUTED),
        ))
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BORDER))
        .style(Style::default().bg(PANEL_BG));

    frame.render_widget(Paragraph::new(content).block(block), area);
}

fn render_footer(frame: &mut Frame, app: &App, area: Rect) {
    let hints = if app.input_mode == InputMode::Search {
        Line::from(vec![
            key_span("Type"),
            Span::styled(" filter  ", Style::default().fg(MUTED)),
            key_span("Enter"),
            Span::styled(" apply  ", Style::default().fg(MUTED)),
            key_span("Esc"),
            Span::styled(" clear", Style::default().fg(MUTED)),
        ])
    } else {
        Line::from(vec![
            key_span("↑/↓"),
            Span::styled(" select  ", Style::default().fg(MUTED)),
            key_span("/"),
            Span::styled(" search  ", Style::default().fg(MUTED)),
            key_span("k"),
            Span::styled(" kill  ", Style::default().fg(MUTED)),
            key_span("d"),
            Span::styled(" dev-only  ", Style::default().fg(MUTED)),
            key_span("s"),
            Span::styled(" sort  ", Style::default().fg(MUTED)),
            key_span("r"),
            Span::styled(" refresh  ", Style::default().fg(MUTED)),
            key_span("q"),
            Span::styled(" quit", Style::default().fg(MUTED)),
        ])
    };

    frame.render_widget(Paragraph::new(hints).alignment(Alignment::Center), area);
}

fn key_span(k: &'static str) -> Span<'static> {
    Span::styled(
        format!(" {k} "),
        Style::default()
            .fg(TEXT)
            .bg(Color::Rgb(34, 34, 44))
            .add_modifier(Modifier::BOLD),
    )
}

fn render_kill_modal(frame: &mut Frame, app: &App, area: Rect) {
    let Some(entry) = app.selected_entry() else {
        return;
    };

    let modal_width = 54.min(area.width.saturating_sub(4));
    let modal_height = 7;
    let x = area.x + (area.width.saturating_sub(modal_width)) / 2;
    let y = area.y + (area.height.saturating_sub(modal_height)) / 2;
    let modal_area = Rect::new(x, y, modal_width, modal_height);

    frame.render_widget(Clear, modal_area);

    let text = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled(" Kill ", Style::default().fg(TEXT)),
            Span::styled(
                &entry.process_name,
                Style::default().fg(RED).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" (PID {}) on :{}?", entry.pid, entry.port),
                Style::default().fg(TEXT),
            ),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                " y ",
                Style::default()
                    .fg(BG)
                    .bg(RED)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" confirm kill    ", Style::default().fg(MUTED)),
            Span::styled(
                " n / Esc ",
                Style::default()
                    .fg(TEXT)
                    .bg(Color::Rgb(42, 42, 54))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" cancel", Style::default().fg(MUTED)),
        ]),
    ];

    let block = Block::default()
        .title(Span::styled(
            " CONFIRM KILL ",
            Style::default().fg(RED).add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(RED))
        .style(Style::default().bg(PANEL_BG));

    frame.render_widget(
        Paragraph::new(text)
            .alignment(Alignment::Center)
            .block(block),
        modal_area,
    );
}
