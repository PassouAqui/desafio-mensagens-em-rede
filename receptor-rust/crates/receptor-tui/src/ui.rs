//! Renderização das telas com ratatui.

use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use ratatui::Frame;

use receptor_core::mensagem::Tipo;

use crate::app::{App, Campo, Tela};

pub fn desenhar(f: &mut Frame, app: &App) {
    match app.tela {
        Tela::Config => tela_config(f, app),
        Tela::Capturando => tela_captura(f, app),
    }
}

fn bloco(titulo: &str) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .title(titulo.to_string())
}

fn campo(rotulo: &str, valor: &str, selecionado: bool) -> Paragraph<'static> {
    let estilo = if selecionado {
        Style::default().fg(Color::Black).bg(Color::Cyan)
    } else {
        Style::default()
    };
    let marca = if selecionado { "> " } else { "  " };
    Paragraph::new(format!("{marca}{valor}"))
        .style(estilo)
        .block(bloco(rotulo))
}

fn tela_config(f: &mut Frame, app: &App) {
    let linhas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // título
            Constraint::Length(3), // porta
            Constraint::Length(3), // saída
            Constraint::Length(3), // filtro
            Constraint::Min(3),    // status
            Constraint::Length(3), // ajuda
        ])
        .split(f.area());

    f.render_widget(
        Paragraph::new("Receptor UDP broadcast — configuração").block(bloco("Desafio de mensagens")),
        linhas[0],
    );
    f.render_widget(
        campo("Porta (o desafio usa 80)", &app.buf_porta, app.campo == Campo::Porta),
        linhas[1],
    );
    f.render_widget(
        campo("Arquivo de saída (CSV)", &app.buf_saida, app.campo == Campo::Saida),
        linhas[2],
    );
    f.render_widget(
        campo(
            "Filtro de IP (vazio = todos)",
            &app.buf_filtro,
            app.campo == Campo::Filtro,
        ),
        linhas[3],
    );
    f.render_widget(
        Paragraph::new(app.status.clone())
            .block(bloco("Status"))
            .wrap(Wrap { trim: true }),
        linhas[4],
    );
    f.render_widget(
        Paragraph::new("↑/↓ ou Tab: mover campo    digite para editar    Enter: iniciar    Esc: sair")
            .block(bloco("Ajuda")),
        linhas[5],
    );
}

fn tela_captura(f: &mut Frame, app: &App) {
    let linhas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // cabeçalho
            Constraint::Min(3),    // lista
            Constraint::Length(3), // ajuda
        ])
        .split(f.area());

    f.render_widget(
        Paragraph::new(format!(
            "Total recebido: {}     IPs distintos: {}",
            app.total,
            app.grupos.len()
        ))
        .block(bloco("Capturando (tempo real)")),
        linhas[0],
    );

    let mut texto: Vec<Line> = Vec::new();
    if app.grupos.is_empty() {
        texto.push(Line::from("Aguardando mensagens..."));
    }
    for (ip, msgs) in &app.grupos {
        texto.push(Line::from(Span::styled(
            format!("● {ip}   ({} frases distintas)", msgs.len()),
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        )));
        for fr in msgs {
            let marca = if fr.tipo == Tipo::Bruto { "[bruto] " } else { "" };
            texto.push(Line::from(format!(
                "    [{}] (x{}) {marca}{}",
                fr.ultimo, fr.vezes, fr.texto
            )));
        }
        texto.push(Line::from(""));
    }
    f.render_widget(
        Paragraph::new(texto)
            .block(bloco("Mensagens por IP de origem"))
            .wrap(Wrap { trim: false }),
        linhas[1],
    );

    f.render_widget(
        Paragraph::new(app.status.clone()).block(bloco("Ajuda")),
        linhas[2],
    );
}
