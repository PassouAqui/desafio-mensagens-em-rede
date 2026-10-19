//! Receptor UDP broadcast com interface de terminal (TUI).
//!
//! Tela de configuração (porta, arquivo de saída, filtro de IP) e, ao iniciar,
//! um painel que mostra as mensagens em tempo real, agrupadas por IP de origem.

mod app;
mod historico;
mod tema;
mod ui;
mod ui_avancado;

use std::io;
use std::time::Duration;

use anyhow::{Context, Result};
use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::{Backend, CrosstermBackend};
use ratatui::Terminal;

use app::App;

fn main() -> Result<()> {
    enable_raw_mode().context("habilitar o modo bruto do terminal")?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen).context("entrar na tela alternativa")?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend).context("inicializar o terminal")?;

    let mut app = App::new();
    let resultado = rodar(&mut terminal, &mut app);
    app.parar_tudo();

    // Restaura o terminal, aconteça o que acontecer.
    disable_raw_mode().context("restaurar o terminal")?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen).context("sair da tela alternativa")?;
    terminal.show_cursor().context("reexibir o cursor")?;

    resultado
}

fn rodar<B: Backend>(terminal: &mut Terminal<B>, app: &mut App) -> Result<()>
where
    B::Error: std::error::Error + Send + Sync + 'static,
{
    loop {
        app.drenar();
        app.tick_recursos();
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
