//! Receptor UDP broadcast com interface de terminal (TUI).
//!
//! Tela de configuração (porta, arquivo de saída, filtro de IP) e, ao iniciar,
//! um painel que mostra as mensagens em tempo real, agrupadas por IP de origem.

mod app;
mod ui;

use std::io;
use std::time::Duration;

use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::{Backend, CrosstermBackend};
use ratatui::Terminal;

use app::App;

fn main() -> io::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new();
    let resultado = rodar(&mut terminal, &mut app);
    app.parar_captura();

    // Restaura o terminal, aconteça o que acontecer.
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    if let Err(e) = resultado {
        eprintln!("erro: {e}");
    }
    Ok(())
}

fn rodar<B: Backend>(terminal: &mut Terminal<B>, app: &mut App) -> io::Result<()> {
    loop {
        app.drenar();
        terminal.draw(|f| ui::desenhar(f, app))?;

        // Espera no máximo 200ms por uma tecla; se nada vier, redesenha (mostra
        // as mensagens que chegaram enquanto isso).
        if event::poll(Duration::from_millis(200))? {
            if let Event::Key(tecla) = event::read()? {
                if tecla.kind == KeyEventKind::Press && app.on_key(tecla.code) {
                    break;
                }
            }
        }
    }
    Ok(())
}
