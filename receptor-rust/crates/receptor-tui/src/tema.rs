//! Paleta da interface.
//!
//! Só as 16 cores ANSI nomeadas: funcionam em qualquer terminal (Terminal do
//! macOS, Windows Terminal, PowerShell, Linux) e acompanham o tema claro/escuro
//! de quem usa. Cores RGB ficariam erradas no Terminal do macOS, que não as
//! suporta.

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, BorderType, Borders};

/// Cor de destaque: títulos, seleção e abas. `LightBlue` (e não `Blue`) para
/// ter contraste em terminais de fundo escuro, onde o azul padrão fica apagado.
pub const ACENTO: Color = Color::LightBlue;
/// Cor secundária: valores e gráficos.
pub const SECUNDARIA: Color = Color::Cyan;
pub const SUCESSO: Color = Color::Green;
pub const ALERTA: Color = Color::Yellow;
pub const ERRO: Color = Color::Red;
/// Texto de apoio (horários, rótulos, bordas sem foco).
pub const APAGADO: Color = Color::DarkGray;

/// Versão do receptor, mostrada no rodapé de todas as telas.
pub const VERSAO: &str = concat!("v", env!("CARGO_PKG_VERSION"));

/// Bloco com borda arredondada; a borda e o título ficam na cor de destaque
/// quando o painel está em foco.
pub fn bloco(titulo: &str, em_foco: bool) -> Block<'static> {
    let cor = if em_foco { ACENTO } else { APAGADO };
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(cor))
        .title(Line::styled(
            format!(" {titulo} "),
            Style::default().fg(ACENTO).add_modifier(Modifier::BOLD),
        ))
}

/// Seleção de uma lista: invertida quando o painel tem o foco, só em negrito
/// quando não tem (mostra onde você estava).
pub fn selecao(em_foco: bool) -> Style {
    if em_foco {
        Style::default()
            .fg(Color::Black)
            .bg(ACENTO)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(ACENTO).add_modifier(Modifier::BOLD)
    }
}

pub fn apagado() -> Style {
    Style::default().fg(APAGADO)
}

/// Tecla de atalho no rodapé (ex.: `Tab`), seguida da descrição em texto normal.
pub fn tecla() -> Style {
    Style::default().fg(ACENTO).add_modifier(Modifier::BOLD)
}
