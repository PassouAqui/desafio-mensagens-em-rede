//! Renderização das telas com ratatui.

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;

use receptor_core::mensagem::{rotulos, Tipo};

use crate::app::{App, Modo, Tela};
use crate::tema::{self, bloco};
use crate::ui_avancado;

pub fn desenhar(f: &mut Frame, app: &App) {
    match app.tela {
        Tela::Config => tela_config(f, app),
        Tela::Capturando if app.avancado => ui_avancado::tela(f, app),
        Tela::Capturando => tela_captura(f, app),
        Tela::Emitindo => tela_emissor(f, app),
    }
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

/// Rodapé de uma linha: atalhos (tecla em destaque + descrição), a mensagem de
/// status em tom apagado e a versão alinhada à direita.
pub fn rodape_com_versao(f: &mut Frame, area: Rect, atalhos: &[(&str, &str)], status: &str) {
    let partes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Min(10),
            Constraint::Length(tema::VERSAO.len() as u16 + 2),
        ])
        .split(area);
    let mut spans = vec![Span::raw(" ")];
    for (tecla, descricao) in atalhos {
        spans.push(Span::styled(*tecla, tema::tecla()));
        spans.push(Span::raw(format!(" {descricao}   ")));
    }
    if !status.is_empty() {
        spans.push(Span::styled(format!("│ {status}"), tema::apagado()));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), partes[0]);
    f.render_widget(
        Paragraph::new(Line::styled(
            format!("{} ", tema::VERSAO),
            Style::default()
                .fg(tema::ACENTO)
                .add_modifier(Modifier::BOLD),
        ))
        .right_aligned(),
        partes[1],
    );
}

fn campo(rotulo: &str, valor: &str, selecionado: bool) -> Paragraph<'static> {
    let (estilo, marca) = if selecionado {
        (
            Style::default()
                .fg(tema::ACENTO)
                .add_modifier(Modifier::BOLD),
            "> ",
        )
    } else {
        (Style::default(), "  ")
    };
    Paragraph::new(format!("{marca}{valor}"))
        .style(estilo)
        .block(bloco(rotulo, selecionado))
}

fn tela_config(f: &mut Frame, app: &App) {
    let linhas = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints_config(app))
        .split(f.area());

    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::raw("Receptor UDP broadcast — "),
            Span::styled("configuração", Style::default().fg(tema::SECUNDARIA)),
        ]))
        .block(bloco("Desafio de mensagens", false)),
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
            .block(bloco("Status", false))
            .wrap(Wrap { trim: true }),
        linhas[idx_status],
    );
    rodape_com_versao(
        f,
        linhas[idx_status + 1],
        &[
            ("↑↓", "campo"),
            ("←→", "modo"),
            ("digite", "editar"),
            ("Enter", "iniciar"),
            ("Esc", "sair"),
        ],
        "",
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

/// Constraints do layout da config: título + N campos + status + rodapé.
fn constraints_config(app: &App) -> Vec<Constraint> {
    let n = campos_config(app).len();
    let mut c = vec![Constraint::Length(3)]; // título
    c.extend(std::iter::repeat_n(Constraint::Length(3), n)); // campos
    c.push(Constraint::Min(3)); // status
    c.push(Constraint::Length(1)); // rodapé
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
            Constraint::Length(1), // rodapé (atalhos + versão)
        ])
        .split(f.area());

    let valor = Style::default().fg(tema::SECUNDARIA);
    let cabecalho = vec![
        Line::from(vec![
            Span::raw("Total recebido: "),
            Span::styled(app.sessao.total.to_string(), valor),
            Span::raw("   IPs: "),
            Span::styled(app.sessao.por_ip.len().to_string(), valor),
            Span::raw("   Grupos identificados: "),
            Span::styled(app.sessao.grupos().len().to_string(), valor),
            Span::raw("   Início: "),
            Span::styled(so_hora(&app.inicio_captura).to_string(), valor),
        ]),
        Line::styled(app.info_salvamento.clone(), tema::apagado()),
    ];
    f.render_widget(
        Paragraph::new(cabecalho).block(bloco("Capturando (tempo real)", true)),
        vertical[0],
    );

    let colunas = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(38), Constraint::Min(20)])
        .split(vertical[1]);

    // Coluna esquerda: lista de IPs, com seleção, grupo, hostname e taxa.
    let mut itens: Vec<Line> = Vec::new();
    if app.sessao.por_ip.is_empty() {
        itens.push(Line::styled("Aguardando mensagens...", tema::apagado()));
    }
    for (i, (ip, msgs)) in app.sessao.por_ip.iter().enumerate() {
        let selecionado = i == app.ip_sel;
        let nome = app.sessao.grupo(ip);
        let rotulo = match nome {
            Some(n) => format!("{ic_ok} {ip}  [{n}]"),
            None => format!("{ic_grupo} {ip} ({})", msgs.len()),
        };
        let estilo = if selecionado {
            tema::selecao(true)
        } else if nome.is_some() {
            Style::default().fg(tema::SUCESSO)
        } else {
            Style::default()
        };
        itens.push(Line::from(Span::styled(rotulo, estilo)));
        itens.push(linha_extra_ip(app, ip));
    }
    f.render_widget(
        Paragraph::new(itens).block(bloco("Grupos (IPs) — ↑/↓", true)),
        colunas[0],
    );

    // Coluna direita: frases do IP selecionado.
    let ip_sel = app.ip_selecionado();
    let titulo_dir = match &ip_sel {
        Some(ip) => format!("Frases de {}", app.sessao.rotulo_ip(ip)),
        None => String::from("Frases"),
    };
    let mut dir: Vec<Line> = Vec::new();
    if let Some(ip) = &ip_sel {
        if let Some(sugestao) = app.sessao.sugestoes_de(ip).next() {
            let outro = sugestao.outro(ip);
            let grupo = app
                .sessao
                .grupo(outro)
                .map_or_else(String::new, |n| format!(" [{n}]"));
            dir.push(Line::styled(
                format!(
                    "≈ Parece o mesmo grupo de {}{grupo}: {}  (s junta)",
                    app.sessao.rotulo_ip(outro),
                    sugestao.motivo()
                ),
                Style::default().fg(tema::ACENTO),
            ));
        }
    }
    if let Some(msgs) = app.mensagens_do_ip_selecionado() {
        for fr in msgs {
            let (marca, cor) = if fr.tipo == Tipo::Bruto {
                (format!("{ic_bruto} "), tema::ERRO)
            } else {
                (String::new(), Color::Reset)
            };
            let mut linha = vec![
                Span::styled(format!("[{}] ", so_hora_ms(&fr.ultimo)), tema::apagado()),
                Span::styled(
                    format!("(x{}) ", fr.vezes),
                    Style::default().fg(tema::SECUNDARIA),
                ),
                Span::styled(format!("{marca}{}", fr.texto), Style::default().fg(cor)),
            ];
            if !fr.alertas.is_empty() {
                linha.push(Span::styled(
                    format!("  [ALERTA: {}]", rotulos(&fr.alertas)),
                    Style::default().fg(tema::ALERTA),
                ));
            }
            dir.push(Line::from(linha));
        }
    }
    if dir.is_empty() {
        dir.push(Line::styled(
            "Selecione um grupo à esquerda.",
            tema::apagado(),
        ));
    }
    f.render_widget(
        Paragraph::new(dir)
            .block(bloco(&titulo_dir, false))
            .wrap(Wrap { trim: false })
            .scroll((app.scroll, 0)),
        colunas[1],
    );

    // Painel de recursos: CPU/memória do sistema e do próprio receptor.
    let u = &app.uso;
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::raw("CPU sistema: "),
            Span::styled(format!("{:.1}%", u.cpu_sistema), valor),
            Span::raw("    RAM: "),
            Span::styled(
                format!("{} / {}", humano(u.mem_usada), humano(u.mem_total)),
                valor,
            ),
            Span::styled("    |    ", tema::apagado()),
            Span::raw("receptor: "),
            Span::styled(
                format!("{} RAM, {:.1}% CPU", humano(u.mem_processo), u.cpu_processo),
                valor,
            ),
        ]))
        .block(bloco("Recursos", false)),
        vertical[2],
    );

    // Rodapé: campo de identificação (se estiver digitando) ou os atalhos.
    if let Some(nome) = &app.editando_nome {
        f.render_widget(
            Paragraph::new(format!(
                " Nome do grupo: {nome}_     Enter: salvar     Esc: cancelar"
            ))
            .style(Style::default().fg(Color::Black).bg(tema::ALERTA)),
            vertical[3],
        );
    } else {
        rodape_com_versao(
            f,
            vertical[3],
            &[
                ("↑↓", "grupo"),
                ("Enter", "identificar"),
                ("s", "juntar sugestão"),
                ("d", "dossiê PDF"),
                ("PgUp/PgDn", "rolar"),
                ("v", "modo avançado"),
                ("Esc", "voltar"),
            ],
            &app.status,
        );
    }
}

/// Segunda linha de um IP na lista: hostname, mensagens no último minuto e,
/// se houver, a sugestão de mesmo grupo.
pub fn linha_extra_ip(app: &App, ip: &str) -> Line<'static> {
    let mut spans = vec![Span::raw("  ")];
    if let Some(h) = app.sessao.hostname(ip) {
        spans.push(Span::styled(
            format!("{h} "),
            Style::default().fg(tema::SECUNDARIA),
        ));
    }
    spans.push(Span::styled(
        format!("{}/min", app.sessao.por_minuto(ip)),
        tema::apagado(),
    ));
    if let Some(s) = app.sessao.sugestoes_de(ip).next() {
        spans.push(Span::styled(
            format!(" ≈ {}", s.outro(ip)),
            Style::default().fg(tema::ACENTO),
        ));
    }
    Line::from(spans)
}

fn tela_emissor(f: &mut Frame, app: &App) {
    let linhas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // cabeçalho
            Constraint::Min(3),    // frases enviadas
            Constraint::Length(1), // rodapé
        ])
        .split(f.area());

    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::raw("Enviando para "),
            Span::styled(
                app.destino_emissor.clone(),
                Style::default().fg(tema::SECUNDARIA),
            ),
            Span::raw("     |     Total enviado: "),
            Span::styled(
                app.total_enviadas.to_string(),
                Style::default().fg(tema::SECUNDARIA),
            ),
        ]))
        .block(bloco("Emissor de teste (enviando)", true)),
        linhas[0],
    );

    let mut texto: Vec<Line> = Vec::new();
    if app.enviadas.is_empty() {
        texto.push(Line::styled("Enviando...", tema::apagado()));
    }
    for frase in app.enviadas.iter().rev() {
        texto.push(Line::from(vec![
            Span::styled("→ ", Style::default().fg(tema::ACENTO)),
            Span::raw(frase.clone()),
        ]));
    }
    f.render_widget(
        Paragraph::new(texto)
            .block(bloco("Frases enviadas (mais recentes no topo)", false))
            .wrap(Wrap { trim: false }),
        linhas[1],
    );

    rodape_com_versao(f, linhas[2], &[("Esc", "voltar")], &app.status);
}

/// Extrai só o horário (HH:MM:SS) de um carimbo ISO como 2026-10-18T14:03:07-03:00.
fn so_hora(iso: &str) -> &str {
    iso.get(11..19).unwrap_or(iso)
}

/// Horário com milissegundos (HH:MM:SS.mmm) de um carimbo ISO como
/// 2026-10-18T14:03:07.123-03:00; sem milissegundos, devolve só HH:MM:SS.
pub fn so_hora_ms(iso: &str) -> &str {
    if iso.get(19..20) == Some(".") {
        iso.get(11..23).unwrap_or(iso)
    } else {
        so_hora(iso)
    }
}

/// Formata bytes em KB/MB/GB para leitura humana.
pub fn humano(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.0} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::app::{Aba, App, Foco};
    use crossterm::event::KeyCode;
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
        app.avancado = true;
        terminal.draw(|f| desenhar(f, &app)).unwrap(); // captura avançada vazia
        app.tela = Tela::Emitindo;
        terminal.draw(|f| desenhar(f, &app)).unwrap(); // emissão
    }

    /// Texto da tela desenhada, linha a linha (para procurar conteúdo).
    fn texto_da_tela(app: &App, largura: u16, altura: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(largura, altura)).unwrap();
        terminal.draw(|f| desenhar(f, app)).unwrap();
        let buffer = terminal.backend().buffer();
        (0..altura)
            .map(|y| {
                (0..largura)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn rodape_mostra_a_versao_nas_telas() {
        let mut app = App::new();
        assert!(texto_da_tela(&app, 120, 30).contains(tema::VERSAO));
        app.tela = Tela::Capturando;
        assert!(texto_da_tela(&app, 120, 30).contains(tema::VERSAO));
        app.avancado = true;
        assert!(texto_da_tela(&app, 120, 30).contains(tema::VERSAO));
    }

    #[test]
    fn modo_avancado_navega_entre_mensagens_e_abas() {
        let mut app = crate::app::testes::app_com_mensagens();
        app.tela = Tela::Capturando;
        app.on_key(KeyCode::Char('v'));
        assert!(app.avancado);

        // Foco nas mensagens, desce para a segunda e abre a aba Hex.
        app.on_key(KeyCode::Tab);
        assert_eq!(app.foco, Foco::Mensagens);
        app.on_key(KeyCode::Down);
        assert_eq!(app.msg_sel, 1);
        app.on_key(KeyCode::Right);
        assert_eq!(app.aba, Aba::Hex);

        let tela = texto_da_tela(&app, 160, 40);
        assert!(tela.contains("Mensagem 2/2"), "{tela}");
        assert!(
            tela.contains("6f 69 20"),
            "hexdump de \"oi \" ausente:\n{tela}"
        );

        app.on_key(KeyCode::Char('4'));
        assert_eq!(app.aba, Aba::Alertas);
        let tela = texto_da_tela(&app, 160, 40);
        assert!(tela.contains("espacos-nas-pontas"), "{tela}");

        // ← a partir da primeira aba volta para a última.
        app.on_key(KeyCode::Char('1'));
        app.on_key(KeyCode::Left);
        assert_eq!(app.aba, Aba::Parecidos);
    }

    #[test]
    fn aba_parecidos_mostra_o_ip_parecido_e_as_frases() {
        let mut app = crate::app::testes::app_mesmo_grupo_em_dois_ips();
        app.on_key(KeyCode::Char('v'));
        app.on_key(KeyCode::Char('6'));
        let tela = texto_da_tela(&app, 180, 40);
        assert!(tela.contains("≈ 10.0.0.2"), "{tela}");
        assert!(tela.contains("2 frases parecidas"), "{tela}");
        assert!(tela.contains("dorme tranquilo"), "{tela}");

        app.on_key(KeyCode::Char('v'));
        let tela = texto_da_tela(&app, 180, 40);
        assert!(tela.contains("Parece o mesmo grupo de 10.0.0.2"), "{tela}");
    }

    #[test]
    fn horario_com_e_sem_milissegundos() {
        assert_eq!(so_hora_ms("2026-10-19T18:33:44.328-03:00"), "18:33:44.328");
        assert_eq!(so_hora_ms("2026-10-19T18:33:44-03:00"), "18:33:44");
    }

    #[test]
    fn formata_bytes_humano() {
        assert_eq!(humano(280), "280 B");
        assert_eq!(humano(512 * 1024), "512 KB");
        assert_eq!(humano(5 * 1024 * 1024), "5 MB");
        assert_eq!(humano(2 * 1024 * 1024 * 1024), "2.0 GB");
    }
}
