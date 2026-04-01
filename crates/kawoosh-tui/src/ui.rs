use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph, Wrap};

use crate::app::{App, Panel, SidebarEntry};

pub fn render(frame: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
        .split(frame.area());

    render_sidebar(frame, app, chunks[0]);
    render_detail(frame, app, chunks[1]);

    // Status bar
    let help = " q:quit  Tab:switch panel  j/k:navigate  s/Enter:send  ";
    let status = Paragraph::new(help)
        .style(Style::default().bg(Color::DarkGray).fg(Color::White));
    let status_area = Rect {
        x: 0,
        y: frame.area().height.saturating_sub(1),
        width: frame.area().width,
        height: 1,
    };
    frame.render_widget(status, status_area);
}

fn render_sidebar(frame: &mut Frame, app: &App, area: Rect) {
    let entries = app.sidebar_entries();
    let selected = app.selected_sidebar_index();

    let items: Vec<ListItem> = entries
        .iter()
        .enumerate()
        .map(|(i, entry)| {
            let (text, style) = match entry {
                SidebarEntry::Collection { name, .. } => {
                    let s = format!(" {} ", name);
                    (s, Style::default().bold().fg(Color::Cyan))
                }
                SidebarEntry::Request { name, .. } => {
                    let s = format!("   {}", name);
                    if i == selected {
                        (s, Style::default().fg(Color::Black).bg(Color::Yellow))
                    } else {
                        (s, Style::default())
                    }
                }
            };
            ListItem::new(text).style(style)
        })
        .collect();

    let border_style = if app.active_panel == Panel::Sidebar {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    let list = List::new(items).block(
        Block::default()
            .title(" Collections ")
            .borders(Borders::ALL)
            .border_style(border_style),
    );

    frame.render_widget(list, area);
}

fn render_detail(frame: &mut Frame, app: &App, area: Rect) {
    let border_style = if app.active_panel == Panel::Detail {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    let block = Block::default()
        .title(" Request / Response ")
        .borders(Borders::ALL)
        .border_style(border_style);

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines: Vec<Line> = Vec::new();

    if let Some(request) = app.current_request() {
        match request {
            kawoosh_core::request::Request::Rest(r) => {
                lines.push(Line::from(vec![
                    Span::styled(
                        r.method.clone(),
                        Style::default().bold().fg(Color::Green),
                    ),
                    Span::raw(" "),
                    Span::raw(r.url.clone()),
                ]));
                if !r.headers.is_empty() {
                    lines.push(Line::raw(""));
                    lines.push(Line::styled(
                        "Headers:",
                        Style::default().bold(),
                    ));
                    let mut keys: Vec<&String> = r.headers.keys().collect();
                    keys.sort();
                    for key in keys {
                        lines.push(Line::raw(format!(
                            "  {}: {}",
                            key, r.headers[key]
                        )));
                    }
                }
                if let Some(body) = &r.body {
                    lines.push(Line::raw(""));
                    lines.push(Line::styled(
                        format!("Body ({}):", body.body_type),
                        Style::default().bold(),
                    ));
                    let body_str =
                        serde_yaml::to_string(&body.content)
                            .unwrap_or_default();
                    for line in body_str.lines() {
                        lines.push(Line::raw(format!("  {}", line)));
                    }
                }
            }
            kawoosh_core::request::Request::GraphQl(r) => {
                lines.push(Line::from(vec![
                    Span::styled(
                        "GRAPHQL",
                        Style::default().bold().fg(Color::Magenta),
                    ),
                    Span::raw(" "),
                    Span::raw(r.url.clone()),
                ]));
                lines.push(Line::raw(""));
                lines.push(Line::styled(
                    "Query:",
                    Style::default().bold(),
                ));
                for line in r.query.lines() {
                    lines.push(Line::raw(format!("  {}", line)));
                }
            }
            kawoosh_core::request::Request::WebSocket(r) => {
                lines.push(Line::from(vec![
                    Span::styled(
                        "WS",
                        Style::default().bold().fg(Color::Blue),
                    ),
                    Span::raw(" "),
                    Span::raw(r.url.clone()),
                ]));
            }
        }
    }

    // Separator
    lines.push(Line::raw(""));
    lines.push(Line::styled(
        "\u{2500}".repeat(inner.width as usize),
        Style::default().fg(Color::DarkGray),
    ));
    lines.push(Line::raw(""));

    // Response or status
    if app.sending {
        lines.push(Line::styled(
            "Sending...",
            Style::default().fg(Color::Yellow),
        ));
    } else if let Some(error) = &app.error {
        lines.push(Line::styled(
            format!("Error: {}", error),
            Style::default().fg(Color::Red),
        ));
    } else if let Some(response) = &app.response {
        let status_color = if response.status < 300 {
            Color::Green
        } else if response.status < 400 {
            Color::Yellow
        } else {
            Color::Red
        };
        lines.push(Line::from(vec![
            Span::styled(
                format!("{} {}", response.status, response.status_text),
                Style::default().bold().fg(status_color),
            ),
            Span::raw(format!("  ({:.0?})", response.duration)),
        ]));
        lines.push(Line::raw(""));

        lines.push(Line::styled("Headers:", Style::default().bold()));
        let mut keys: Vec<&String> = response.headers.keys().collect();
        keys.sort();
        for key in keys {
            lines.push(Line::raw(format!(
                "  {}: {}",
                key, response.headers[key]
            )));
        }
        lines.push(Line::raw(""));

        lines.push(Line::styled("Body:", Style::default().bold()));
        if response.exceeds_display_threshold() {
            lines.push(Line::raw(format!(
                "  ({} bytes, too large)",
                response.body_size()
            )));
        } else if let Some(text) = response.body.as_text() {
            let display = if let Ok(json) =
                serde_json::from_str::<serde_json::Value>(text)
            {
                serde_json::to_string_pretty(&json)
                    .unwrap_or_else(|_| text.to_string())
            } else {
                text.to_string()
            };
            for line in display.lines() {
                lines.push(Line::raw(format!("  {}", line)));
            }
        } else {
            lines.push(Line::raw(format!(
                "  ({} bytes, binary)",
                response.body_size()
            )));
        }
    } else {
        lines.push(Line::styled(
            "Press Enter or 's' to send request",
            Style::default().fg(Color::DarkGray),
        ));
    }

    let paragraph = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .scroll((app.scroll_offset, 0));

    frame.render_widget(paragraph, inner);
}
