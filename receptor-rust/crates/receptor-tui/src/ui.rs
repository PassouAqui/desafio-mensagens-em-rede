//! Renderização das telas com ratatui.

use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use ratatui::Frame;

use receptor_core::mensagem::{rotulos, Tipo};

use crate::app::{App, Modo, Tela};

pub fn desenhar(f: &mut Frame, app: &App) {
    match app.tela {
        Tela::Config => tela_config(f, app),
        Tela::Capturando => tela_captura(f, app),
        Tela::Emitindo => tela_emissor(f, app),
    }
}

fn bloco(titulo: &str) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .title(titulo.to_string())
}

/// Ícones da lista de grupos: (grupo, identificado, inspecionar).
///
/// Um programa de terminal não consegue consultar a fonte em tempo de execução,
/// então usamos glifos **padrão** do Unicode, que o próprio SO resolve por
/// *font fallback* (Windows, macOS e Linux têm fontes de símbolos no sistema).
/// Evitamos ícones Nerd Font (área de uso privado), que só existem em fontes
/// especiais e apareciam como quadrado vazio sem elas. Cada SO tem seu conjunto
/// abaixo, fácil de ajustar se algum glifo não renderizar.
fn icones() -> (&'static str, &'static str, &'static str) {
    #[cfg(target_os = "windows")]
    {
        ("•", "✓", "!")
    }
    #[cfg(target_os = "macos")]
    {
        ("•", "✓", "!")
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        ("●", "✓", "!")
    }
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
        .constraints(constraints_config(app))
        .split(f.area());

    f.render_widget(
        Paragraph::new("Receptor UDP broadcast — configuração")
            .block(bloco("Desafio de mensagens")),
        linhas[0],
    );

    // Lista de campos (rótulo, valor) conforme o modo.
    let campos = campos_config(app);
    for (i, (rotulo, valor)) in campos.iter().enumerate() {
        f.render_widget(campo(rotulo, valor, app.campo == i), linhas[i + 1]);
    }

    let idx_status = campos.len() + 1;
    f.render_widget(
        Paragraph::new(app.status.clone())
            .block(bloco("Status"))
            .wrap(Wrap { trim: true }),
        linhas[idx_status],
    );
    f.render_widget(
        Paragraph::new(
            "↑/↓: mover campo   ←/→: trocar modo   digite para editar   Enter: iniciar   Esc: sair",
        )
        .block(bloco("Ajuda")),
        linhas[idx_status + 1],
    );
}

/// Campos da configuração (rótulo, valor) de acordo com o modo escolhido.
fn campos_config(app: &App) -> Vec<(String, String)> {
    let modo_txt = match app.modo {
        Modo::Receptor => "Receptor (capturar) — modo da atividade",
        Modo::EmissorTeste => "Emissor de teste (enviar) — só para testar em casa",
    };
    let mut campos = vec![
        (String::from("Modo  (←/→ troca)"), modo_txt.to_string()),
        (String::from("Porta (atividade: 80)"), app.buf_porta.clone()),
    ];
    match app.modo {
        Modo::Receptor => {
            campos.push((
                String::from("Arquivo de saída (CSV)"),
                app.buf_saida.clone(),
            ));
            campos.push((
                String::from("Filtro de IP (vazio = todos)"),
                app.buf_filtro.clone(),
            ));
        }
        Modo::EmissorTeste => {
            campos.push((
                String::from("Endereço de destino (broadcast)"),
                app.buf_endereco.clone(),
            ));
            campos.push((
                String::from("Intervalo entre frases (segundos)"),
                app.buf_intervalo.clone(),
            ));
            campos.push((
                String::from("Frases (separe com ;  — vazio = padrão)"),
                app.buf_frases.clone(),
            ));
        }
    }
    campos
}

/// Constraints do layout da config: título + N campos + status + ajuda.
fn constraints_config(app: &App) -> Vec<Constraint> {
    let n = campos_config(app).len();
    let mut c = vec![Constraint::Length(3)]; // título
    c.extend(std::iter::repeat_n(Constraint::Length(3), n)); // campos
    c.push(Constraint::Min(3)); // status
    c.push(Constraint::Length(3)); // ajuda
    c
}

fn tela_captura(f: &mut Frame, app: &App) {
    let (ic_grupo, ic_ok, ic_bruto) = icones();

    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4), // cabeçalho (totais + onde salva)
            Constraint::Min(3),    // corpo (duas colunas)
            Constraint::Length(3), // recursos (CPU/memória)
            Constraint::Length(3), // ajuda / campo de identificação
        ])
        .split(f.area());

    let cabecalho = vec![
        Line::from(format!(
            "Total recebido: {}   IPs: {}   Identificados: {}   Início: {}",
            app.total,
            app.grupos.len(),
            app.identificacoes.len(),
            so_hora(&app.inicio_captura)
        )),
        Line::from(Span::styled(
            app.info_salvamento.clone(),
            Style::default().fg(Color::Gray),
        )),
    ];
    f.render_widget(
        Paragraph::new(cabecalho).block(bloco("Capturando (tempo real)")),
        vertical[0],
    );

    let colunas = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(38), Constraint::Min(20)])
        .split(vertical[1]);

    // Coluna esquerda: lista de IPs (grupos), com seleção e identificação.
    let mut itens: Vec<Line> = Vec::new();
    if app.grupos.is_empty() {
        itens.push(Line::from("Aguardando mensagens..."));
    }
    for (i, (ip, msgs)) in app.grupos.iter().enumerate() {
        let selecionado = i == app.ip_sel;
        let nome = app.identificacoes.get(ip);
        let rotulo = match nome {
            Some(n) => format!("{ic_ok} {ip}  [{n}]"),
            None => format!("{ic_grupo} {ip} ({})", msgs.len()),
        };
        let estilo = if selecionado {
            Style::default().fg(Color::Black).bg(Color::Cyan)
        } else if nome.is_some() {
            Style::default().fg(Color::Green)
        } else {
            Style::default()
        };
        itens.push(Line::from(Span::styled(rotulo, estilo)));
    }
    f.render_widget(
        Paragraph::new(itens).block(bloco("Grupos (IPs) — ↑/↓")),
        colunas[0],
    );

    // Coluna direita: frases do IP selecionado.
    let ip_sel = app.ip_selecionado();
    let titulo_dir = match &ip_sel {
        Some(ip) => format!("Frases de {ip}"),
        None => String::from("Frases"),
    };
    let mut dir: Vec<Line> = Vec::new();
    if let Some(ip) = &ip_sel {
        if let Some(msgs) = app.grupos.get(ip) {
            for fr in msgs {
                let (marca, cor) = if fr.tipo == Tipo::Bruto {
                    (format!("{ic_bruto} "), Color::Red)
                } else {
                    (String::new(), Color::White)
                };
                let mut linha = vec![Span::styled(
                    format!("[{}] (x{}) {marca}{}", fr.ultimo, fr.vezes, fr.texto),
                    Style::default().fg(cor),
                )];
                if !fr.alertas.is_empty() {
                    linha.push(Span::styled(
                        format!("  [ALERTA: {}]", rotulos(&fr.alertas)),
                        Style::default().fg(Color::Yellow),
                    ));
                }
                dir.push(Line::from(linha));
            }
        }
    }
    if dir.is_empty() {
        dir.push(Line::from("Selecione um grupo à esquerda."));
    }
    f.render_widget(
        Paragraph::new(dir)
            .block(bloco(&titulo_dir))
            .wrap(Wrap { trim: false })
            .scroll((app.scroll, 0)),
        colunas[1],
    );

    // Painel de recursos: CPU/memória do sistema e do próprio receptor.
    let u = &app.uso;
    f.render_widget(
        Paragraph::new(format!(
            "CPU sistema: {:.1}%    RAM: {} / {}    |    receptor: {} RAM, {:.1}% CPU",
            u.cpu_sistema,
            humano(u.mem_usada),
            humano(u.mem_total),
            humano(u.mem_processo),
            u.cpu_processo,
        ))
        .block(bloco("Recursos")),
        vertical[2],
    );

    // Rodapé: campo de identificação (se estiver digitando) ou a barra de ajuda.
    let (texto_ajuda, estilo_ajuda) = match &app.editando_nome {
        Some(nome) => (
            format!("Nome do grupo: {nome}_     Enter: salvar     Esc: cancelar"),
            Style::default().fg(Color::Black).bg(Color::Yellow),
        ),
        None => (
            String::from(
                "↑/↓ grupo   Enter: identificar   d: dossiê PDF   PgUp/PgDn: rolar   Esc: voltar",
            ),
            Style::default(),
        ),
    };
    f.render_widget(
        Paragraph::new(texto_ajuda)
            .style(estilo_ajuda)
            .block(bloco("Ajuda")),
        vertical[3],
    );
}

fn tela_emissor(f: &mut Frame, app: &App) {
    let linhas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // cabeçalho
            Constraint::Min(3),    // frases enviadas
            Constraint::Length(3), // ajuda
        ])
        .split(f.area());

    f.render_widget(
        Paragraph::new(format!(
            "Enviando para {}     |     Total enviado: {}",
            app.destino_emissor, app.total_enviadas
        ))
        .block(bloco("Emissor de teste (enviando)")),
        linhas[0],
    );

    let mut texto: Vec<Line> = Vec::new();
    if app.enviadas.is_empty() {
        texto.push(Line::from("Enviando..."));
    }
    for frase in app.enviadas.iter().rev() {
        texto.push(Line::from(format!("→ {frase}")));
    }
    f.render_widget(
        Paragraph::new(texto)
            .block(bloco("Frases enviadas (mais recentes no topo)"))
            .wrap(Wrap { trim: false }),
        linhas[1],
    );

    f.render_widget(
        Paragraph::new(app.status.clone()).block(bloco("Ajuda")),
        linhas[2],
    );
}

/// Extrai só o horário (HH:MM:SS) de um carimbo ISO como 2026-10-18T14:03:07-03:00.
fn so_hora(iso: &str) -> &str {
    iso.get(11..19).unwrap_or(iso)
}

/// Formata bytes em KB/MB/GB para leitura humana.
fn humano(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.0} MB", b / MB)
    } else {
        format!("{:.0} KB", b / KB)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::app::App;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    #[test]
    fn desenha_as_telas_sem_panico() {
        let mut app = App::new();
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        terminal.draw(|f| desenhar(f, &app)).unwrap(); // config (receptor)
        app.modo = Modo::EmissorTeste;
        terminal.draw(|f| desenhar(f, &app)).unwrap(); // config (emissor)
        app.tela = Tela::Capturando;
        terminal.draw(|f| desenhar(f, &app)).unwrap(); // captura
        app.tela = Tela::Emitindo;
        terminal.draw(|f| desenhar(f, &app)).unwrap(); // emissão
    }

    #[test]
    fn formata_bytes_humano() {
        assert_eq!(humano(512 * 1024), "512 KB");
        assert_eq!(humano(5 * 1024 * 1024), "5 MB");
        assert_eq!(humano(2 * 1024 * 1024 * 1024), "2.0 GB");
    }
}
