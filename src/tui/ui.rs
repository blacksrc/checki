use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Clear, Gauge, Paragraph, Row, Table};
use ratatui::Frame;

use crate::checker::CheckResult;

use super::app::{App, Phase};
use super::settings::{FIELD_COUNT, FIELD_KINDS, FIELD_LABELS, FieldKind};

pub fn draw(frame: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // title
            Constraint::Length(3), // progress
            Constraint::Min(8),   // results table
            Constraint::Length(5), // stats + alerts
            Constraint::Length(1), // footer
        ])
        .split(frame.area());

    draw_title(frame, app, chunks[0]);
    draw_progress(frame, app, chunks[1]);
    draw_table(frame, app, chunks[2]);
    draw_stats(frame, app, chunks[3]);
    draw_footer(frame, app, chunks[4]);

    if app.show_settings {
        draw_settings_overlay(frame, app);
    }
}

fn draw_title(frame: &mut Frame, app: &App, area: Rect) {
    let phase_str = match app.phase {
        Phase::Checking => "Checking...",
        Phase::Done => "Done",
    };
    let phase_color = match app.phase {
        Phase::Checking => Color::Yellow,
        Phase::Done => Color::Green,
    };

    let title_line = Line::from(vec![
        Span::styled(
            "  checki",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(
            &app.url,
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(phase_str, Style::default().fg(phase_color)),
    ]);

    let search = app.search_text();
    let config = if let Some(ref s) = search {
        format!(
            "  count={}  timeout={}s  search=\"{}\"",
            app.target_count(),
            app.timeout_secs(),
            s
        )
    } else {
        format!(
            "  count={}  timeout={}s",
            app.target_count(),
            app.timeout_secs()
        )
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let text = vec![
        title_line,
        Line::from(Span::styled(config, Style::default().fg(Color::DarkGray))),
    ];
    frame.render_widget(Paragraph::new(text), inner);
}

fn draw_progress(frame: &mut Frame, app: &App, area: Rect) {
    let ratio = app.progress_ratio();
    let label = format!("{}/{} consecutive", app.consecutive, app.target_count());
    let color = if app.phase == Phase::Done {
        Color::Green
    } else if ratio > 0.0 {
        Color::Cyan
    } else {
        Color::DarkGray
    };

    let gauge = Gauge::default()
        .block(
            Block::default()
                .title(" Progress ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::DarkGray)),
        )
        .gauge_style(Style::default().fg(color))
        .ratio(ratio)
        .label(label);

    frame.render_widget(gauge, area);
}

fn draw_table(frame: &mut Frame, app: &App, area: Rect) {
    let header = Row::new(vec![
        Cell::from(" # "),
        Cell::from(" Time "),
        Cell::from(" Status "),
        Cell::from(" Label "),
        Cell::from(" Response "),
        Cell::from(" Consecutive "),
    ])
    .style(
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    );

    let block = Block::default()
        .title(" Results ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray));

    let inner_height = area.height.saturating_sub(3) as usize;
    let start = app.table_offset;
    let end = (start + inner_height).min(app.results.len());
    let target = app.target_count();

    let mut rows = Vec::new();
    for i in start..end {
        let r = &app.results[i];
        let (icon, style) = if r.success {
            ("OK", Style::default().fg(Color::Green))
        } else {
            ("FAIL", Style::default().fg(Color::Red))
        };

        let consecutive = compute_consecutive_at(&app.results, i, target);
        let ts = r.timestamp.format("%H:%M:%S").to_string();

        rows.push(
            Row::new(vec![
                Cell::from(format!(" {} ", i + 1)),
                Cell::from(format!(" {} ", ts)),
                Cell::from(format!(" [{}] ", icon)),
                Cell::from(format!(" {} ", r.label)),
                Cell::from(format!(" {:.2}s ", r.elapsed_secs)),
                Cell::from(format!(" {} ", consecutive)),
            ])
            .style(style),
        );
    }

    let table = Table::new(
        rows,
        [
            Constraint::Length(5),
            Constraint::Length(10),
            Constraint::Length(8),
            Constraint::Min(20),
            Constraint::Length(10),
            Constraint::Length(15),
        ],
    )
    .header(header)
    .block(block);

    frame.render_widget(table, area);
}

fn compute_consecutive_at(results: &[CheckResult], idx: usize, target: u32) -> String {
    let mut consecutive: u32 = 0;
    for r in &results[..=idx] {
        if r.success {
            consecutive += 1;
        } else {
            consecutive = 0;
        }
    }
    format!("{}/{}", consecutive, target)
}

fn draw_stats(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .title(" Statistics ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines = vec![];

    if !app.results.is_empty() {
        lines.push(Line::from(vec![
            Span::styled("  Min: ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("{:.2}s", app.stats.min),
                Style::default().fg(Color::White),
            ),
            Span::styled("  Max: ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("{:.2}s", app.stats.max),
                Style::default().fg(Color::White),
            ),
            Span::styled("  Avg: ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("{:.2}s", app.stats.avg),
                Style::default().fg(Color::White),
            ),
        ]));
        lines.push(Line::from(vec![
            Span::styled("  Attempts: ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("{}", app.results.len()),
                Style::default().fg(Color::White),
            ),
            Span::styled("  Passed: ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("{}/{}", app.passed_count(), app.results.len()),
                Style::default().fg(Color::Green),
            ),
        ]));
    }

    for msg in &app.alert_messages {
        lines.push(Line::from(Span::styled(
            format!("  {msg}"),
            Style::default().fg(Color::Yellow),
        )));
    }

    frame.render_widget(Paragraph::new(lines), inner);
}

fn draw_footer(frame: &mut Frame, app: &App, area: Rect) {
    let mut parts: Vec<Span> = vec![Span::styled(
        " [q] Quit  [s] Settings  [↑/↓] Scroll",
        Style::default().fg(Color::DarkGray),
    )];

    if app.sound_playing {
        parts.push(Span::styled(
            "  [x] Stop Sound",
            Style::default().fg(Color::Yellow),
        ));
        parts.push(Span::styled(
            "  ♪ Playing...",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ));
    } else {
        let status = match app.phase {
            Phase::Checking => "  Checking...",
            Phase::Done => "  Done",
        };
        parts.push(Span::styled(status, Style::default().fg(Color::DarkGray)));
    }

    let footer = Paragraph::new(Line::from(parts));
    frame.render_widget(footer, area);
}

fn draw_settings_overlay(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let overlay_width = 56u16.min(area.width.saturating_sub(4));
    let overlay_height = (FIELD_COUNT as u16 + 5).min(area.height.saturating_sub(2));
    let x = (area.width.saturating_sub(overlay_width)) / 2;
    let y = (area.height.saturating_sub(overlay_height)) / 2;
    let overlay_area = Rect::new(x, y, overlay_width, overlay_height);

    frame.render_widget(Clear, overlay_area);

    let block = Block::default()
        .title(" Settings (Enter=edit, Esc=close) ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));
    let inner = block.inner(overlay_area);
    frame.render_widget(block, overlay_area);

    let editor = &app.settings_editor;
    let mut lines = Vec::new();

    for i in 0..FIELD_COUNT {
        let label = FIELD_LABELS[i];
        let is_focused = i == editor.focused;

        let value = if is_focused && editor.editing {
            let cursor = if FIELD_KINDS[i] == FieldKind::Toggle {
                String::new()
            } else {
                format!("{}█", editor.edit_buffer)
            };
            cursor
        } else {
            editor.field_value(i, &app.shared_settings)
        };

        let label_style = if is_focused {
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::DarkGray)
        };

        let value_style = if is_focused && editor.editing {
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::UNDERLINED)
        } else if is_focused {
            Style::default().fg(Color::White)
        } else {
            Style::default().fg(Color::Gray)
        };

        let arrow = if is_focused { "▸ " } else { "  " };

        lines.push(Line::from(vec![
            Span::styled(arrow, label_style),
            Span::styled(format!("{:<15}", label), label_style),
            Span::styled(value, value_style),
        ]));
    }

    // Error message
    if let Some(ref err) = editor.error_msg {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!("  Error: {err}"),
            Style::default().fg(Color::Red),
        )));
    }

    frame.render_widget(Paragraph::new(lines), inner);
}
