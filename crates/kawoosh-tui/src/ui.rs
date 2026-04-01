use ratatui::prelude::*;
use ratatui::widgets::Paragraph;

use crate::app::App;

pub fn render(frame: &mut Frame, _app: &App) {
    frame.render_widget(
        Paragraph::new("Kawoosh TUI - loading..."),
        frame.area(),
    );
}
