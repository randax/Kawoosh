use std::io;
use std::path::PathBuf;

use crossterm::event::{self, Event, KeyCode, KeyModifiers};
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen,
    LeaveAlternateScreen,
};
use crossterm::ExecutableCommand;
use ratatui::prelude::*;

use kawoosh_core::loader::Workspace;

mod app;
mod ui;

use app::{App, Panel};

#[tokio::main]
async fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let ws_path = if args.len() > 1 {
        PathBuf::from(&args[1])
    } else {
        std::env::current_dir()?
    };

    let env_name = args
        .iter()
        .position(|a| a == "--env")
        .and_then(|i| args.get(i + 1).cloned());

    let workspace = match Workspace::load(&ws_path) {
        Ok(ws) => ws,
        Err(e) => {
            eprintln!("Error loading workspace: {}", e);
            std::process::exit(1);
        }
    };

    if workspace.collections.is_empty() {
        eprintln!("No collections found in workspace");
        std::process::exit(1);
    }

    let mut app = App::new(workspace, env_name);

    enable_raw_mode()?;
    io::stdout().execute(EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(io::stdout());
    let mut terminal = Terminal::new(backend)?;

    loop {
        terminal.draw(|frame| ui::render(frame, &app))?;

        if event::poll(std::time::Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.modifiers.contains(KeyModifiers::CONTROL)
                    && key.code == KeyCode::Char('c')
                {
                    app.should_quit = true;
                }

                match key.code {
                    KeyCode::Char('q') => app.should_quit = true,
                    KeyCode::Up | KeyCode::Char('k') => {
                        if app.active_panel == Panel::Sidebar {
                            app.move_up();
                        } else {
                            app.scroll_up();
                        }
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        if app.active_panel == Panel::Sidebar {
                            app.move_down();
                        } else {
                            app.scroll_down();
                        }
                    }
                    KeyCode::Tab => app.toggle_panel(),
                    KeyCode::Enter | KeyCode::Char('s') => {
                        if !app.sending {
                            app.send_request().await;
                        }
                    }
                    _ => {}
                }
            }
        }

        if app.should_quit {
            break;
        }
    }

    disable_raw_mode()?;
    io::stdout().execute(LeaveAlternateScreen)?;

    Ok(())
}
