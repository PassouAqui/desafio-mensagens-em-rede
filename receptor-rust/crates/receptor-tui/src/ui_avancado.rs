//! Modo avançado da captura: três colunas (IPs → mensagens → detalhe com abas),
//! gráficos de recursos e tráfego, e rodapé com atalhos e versão.

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Axis, Chart, Dataset, GraphType, List, ListItem, ListState, Paragraph, Tabs, Wrap,
};
use ratatui::Frame;

use receptor_core::formato::{hexdump, json_formatado};
use receptor_core::mensagem::Tipo;

use receptor_core::sessao::MensagemAgrupada;

use crate::app::{Aba, App, Foco};
use crate::historico::{Serie, AMOSTRAS};
use crate::tema::{self, bloco};
use crate::ui::{humano, so_hora_ms};

pub fn tela(f: &mut Frame, app: &App) {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // cabeçalho
            Constraint::Min(8),    // três colunas
            Constraint::Length(7), // gráficos
            Constraint::Length(1), // rodapé
        ])
        .split(f.area());

    cabecalho(f, app, vertical[0]);

    let colunas = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(30),
            Constraint::Percentage(38),
            Constraint::Min(30),
        ])
        .split(vertical[1]);
    coluna_ips(f, app, colunas[0]);
    coluna_mensagens(f, app, colunas[1]);
    coluna_detalhe(f, app, colunas[2]);

    graficos(f, app, vertical[2]);
    rodape(f, app, vertical[3]);
}

fn cabecalho(f: &mut Frame, app: &App, area: Rect) {
    let segundos = app.inicio_instante.elapsed().as_secs();
    let decorrido = format!(
        "{:02}:{:02}:{:02}",
        segundos / 3600,
        segundos / 60 % 60,
        segundos % 60
    );
    let alertas = app.sessao.com_alerta();
    let linha = Line::from(vec![
        Span::styled(
            " Receptor ",
            Style::default()
                .fg(tema::ACENTO)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(tema::VERSAO, tema::apagado()),
        Span::raw(format!(
            "  porta {}  capturando {decorrido}  ",
            app.porta_captura
        )),
        Span::styled(
            format!("{} msgs", app.sessao.total),
            Style::default().fg(tema::SECUNDARIA),
        ),
        Span::raw(" · "),
        Span::styled(
            format!("{} IPs", app.sessao.por_ip.len()),
            Style::default().fg(tema::SECUNDARIA),
        ),
        Span::raw(" · "),
        Span::styled(
            format!("{} grupos", app.sessao.grupos().len()),
            Style::default().fg(tema::SUCESSO),
        ),
        Span::raw(" · "),
        Span::styled(
            format!("{alertas} com alerta"),
            Style::default().fg(tema::ALERTA),
        ),
        Span::raw("   "),
        Span::styled(
            "● REC",
            Style::default().fg(tema::ERRO).add_modifier(Modifier::BOLD),
        ),
    ]);
    f.render_widget(Paragraph::new(linha), area);
}

fn coluna_ips(f: &mut Frame, app: &App, area: Rect) {
    let em_foco = app.foco == Foco::Ips;
    let itens: Vec<ListItem> = app
        .sessao
        .por_ip
        .iter()
        .map(|(ip, msgs)| {
            let com_alerta = msgs.iter().filter(|m| !m.alertas.is_empty()).count();
            let mut spans = vec![
                Span::raw(format!("{ip} ")),
                Span::styled(format!("({})", msgs.len()), tema::apagado()),
            ];
            if com_alerta > 0 {
                spans.push(Span::styled(
                    format!(" !{com_alerta}"),
                    Style::default().fg(tema::ALERTA),
                ));
            }
            let mut linhas = vec![Line::from(spans), crate::ui::linha_extra_ip(app, ip)];
            if let Some(nome) = app.sessao.grupo(ip) {
                linhas.push(Line::styled(
                    format!("  ✓ {nome}"),
                    Style::default().fg(tema::SUCESSO),
                ));
            }
            ListItem::new(linhas)
        })
        .collect();
    let lista = if itens.is_empty() {
        List::new([ListItem::new(Line::styled(
            "Aguardando mensagens...",
            tema::apagado(),
        ))])
    } else {
        List::new(itens)
    };
    let mut estado = ListState::default().with_selected(Some(app.ip_sel));
    f.render_stateful_widget(
        lista
            .block(bloco("IPs", em_foco))
            .highlight_style(tema::selecao(em_foco))
            .highlight_symbol("> "),
        area,
        &mut estado,
    );
}

fn coluna_mensagens(f: &mut Frame, app: &App, area: Rect) {
    let em_foco = app.foco == Foco::Mensagens;
    let msgs = app.mensagens_do_ip_selecionado().unwrap_or_default();
    let titulo = match app.ip_selecionado() {
        Some(ip) => format!("Mensagens · {ip} ({})", msgs.len()),
        None => String::from("Mensagens"),
    };
    let itens: Vec<ListItem> = msgs.iter().map(item_mensagem).collect();
    let mut estado = ListState::default().with_selected((!msgs.is_empty()).then_some(app.msg_sel));
    f.render_stateful_widget(
        List::new(itens)
            .block(bloco(&titulo, em_foco))
            .highlight_style(tema::selecao(em_foco))
            .highlight_symbol("> "),
        area,
        &mut estado,
    );
}

fn item_mensagem(m: &MensagemAgrupada) -> ListItem<'static> {
    let cor_texto = if m.tipo == Tipo::Bruto {
        tema::ERRO
    } else {
        ratatui::style::Color::Reset
    };
    let mut spans = vec![
        Span::styled(format!("{} ", so_hora_ms(&m.ultimo)), tema::apagado()),
        Span::styled(
            format!("x{:<3} ", m.vezes),
            Style::default().fg(tema::SECUNDARIA),
        ),
    ];
    if !m.alertas.is_empty() {
        spans.push(Span::styled("! ", Style::default().fg(tema::ALERTA)));
    }
    spans.push(Span::styled(
        m.texto.clone(),
        Style::default().fg(cor_texto),
    ));
    ListItem::new(Line::from(spans))
}

fn coluna_detalhe(f: &mut Frame, app: &App, area: Rect) {
    let em_foco = app.foco == Foco::Detalhe;
    let total = app.mensagens_do_ip_selecionado().map_or(0, <[_]>::len);
    let titulo = match (app.mensagem_selecionada(), app.ip_selecionado()) {
        (Some(_), Some(ip)) => format!("Mensagem {}/{total} · {ip}", app.msg_sel + 1),
        _ => String::from("Mensagem"),
    };
    let caixa = bloco(&titulo, em_foco);
    let interno = caixa.inner(area);
    f.render_widget(caixa, area);

    let partes = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(2), Constraint::Min(1)])
        .split(interno);

    let abas = Tabs::new(Aba::TODAS.iter().enumerate().map(|(i, a)| {
        Line::from(vec![
            Span::styled(format!("{} ", i + 1), tema::apagado()),
            Span::raw(a.titulo()),
        ])
    }))
    .select(app.aba.indice())
    .style(tema::apagado())
    .highlight_style(
        Style::default()
            .fg(tema::ACENTO)
            .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
    )
    .divider(" ");
    f.render_widget(abas, partes[0]);

    if app.aba == Aba::Parecidos {
        f.render_widget(
            Paragraph::new(conteudo_parecidos(app))
                .wrap(Wrap { trim: false })
                .scroll((app.scroll_detalhe, 0)),
            partes[1],
        );
        return;
    }
    let Some(m) = app.mensagem_selecionada() else {
        f.render_widget(
            Paragraph::new(Line::styled(
                "Selecione um IP e uma mensagem (Tab troca a coluna).",
                tema::apagado(),
            )),
            partes[1],
        );
        return;
    };
    let conteudo = conteudo_aba(app.aba, m, partes[1].width);
    f.render_widget(
        Paragraph::new(conteudo)
            .wrap(Wrap { trim: false })
            .scroll((app.scroll_detalhe, 0)),
        partes[1],
    );
}

/// Linhas da aba escolhida para a mensagem. `largura` decide quantos bytes
/// cabem por linha no hexdump.
pub fn conteudo_aba(aba: Aba, m: &MensagemAgrupada, largura: u16) -> Vec<Line<'static>> {
    match aba {
        Aba::Texto => {
            let mut linhas = vec![Line::raw(m.texto.clone()), Line::raw("")];
            linhas.push(rotulo_valor("tipo", m.tipo.rotulo()));
            if m.tipo == Tipo::Bruto {
                linhas.push(Line::styled(
                    "Formato não reconhecido: mostrado como chegou. Veja Hex e JSON.",
                    tema::apagado(),
                ));
            }
            linhas
        }
        Aba::Hex => {
            // Linha de 16 bytes: "0000" + 2 + 47 de hex ("xx " x16 sem o último
            // espaço) + 2 + 16 de ASCII = 71 colunas.
            const LARGURA_16_BYTES: u16 = 4 + 2 + 47 + 2 + 16;
            let por_linha = if largura >= LARGURA_16_BYTES { 16 } else { 8 };
            let mut linhas: Vec<Line> = hexdump(&m.payload, por_linha)
                .into_iter()
                .map(|l| {
                    let (deslocamento, resto) = l.split_at(4);
                    Line::from(vec![
                        Span::styled(deslocamento.to_string(), tema::apagado()),
                        Span::raw(resto.to_string()),
                    ])
                })
                .collect();
            if linhas.is_empty() {
                linhas.push(Line::styled("(payload vazio)", tema::apagado()));
            }
            linhas.push(Line::raw(""));
            linhas.push(Line::styled(
                format!("{} bytes", m.payload.len()),
                tema::apagado(),
            ));
            linhas
        }
        Aba::Json => match json_formatado(&m.payload) {
            Some(json) => json.into_iter().map(Line::raw).collect(),
            None => vec![Line::styled("Não é JSON válido.", tema::apagado())],
        },
        Aba::Alertas => {
            if m.alertas.is_empty() {
                return vec![Line::styled(
                    "Nenhum alerta: nada indica informação escondida.",
                    Style::default().fg(tema::SUCESSO),
                )];
            }
            m.alertas
                .iter()
                .flat_map(|a| {
                    [
                        Line::styled(
                            format!("! {}", a.rotulo()),
                            Style::default()
                                .fg(tema::ALERTA)
                                .add_modifier(Modifier::BOLD),
                        ),
                        Line::raw(format!("  {}", a.descricao())),
                        Line::raw(""),
                    ]
                })
                .collect()
        }
        // Não depende da mensagem: ver `conteudo_parecidos`.
        Aba::Parecidos => Vec::new(),
        Aba::Info => {
            let mut linhas = vec![
                rotulo_valor("origem", &m.origem),
                rotulo_valor("tamanho", &format!("{} bytes", m.payload.len())),
                rotulo_valor("tipo", m.tipo.rotulo()),
                rotulo_valor("recebida", &format!("{} vez(es)", m.vezes)),
                rotulo_valor("primeira", &m.primeiro),
                rotulo_valor("última", &m.ultimo),
                Line::raw(""),
                Line::styled(
                    format!("Últimas chegadas ({}):", m.horarios.len()),
                    tema::apagado(),
                ),
            ];
            linhas.extend(
                m.horarios
                    .iter()
                    .rev()
                    .map(|h| Line::raw(format!("  {}", so_hora_ms(h)))),
            );
            linhas
        }
    }
}

/// Aba Parecidos: hostname do IP selecionado e os IPs que parecem ser do
/// mesmo grupo, com as frases que batem (a evidência para mostrar).
pub fn conteudo_parecidos(app: &App) -> Vec<Line<'static>> {
    let Some(ip) = app.ip_selecionado() else {
        return vec![Line::styled("Selecione um IP.", tema::apagado())];
    };
    let hostname = match app.sessao.hostnames.get(&ip) {
        Some(h) => format!("{} (por {})", h.nome, h.fonte.rotulo()),
        None => String::from("não respondeu (NetBIOS, mDNS, DNS reverso)"),
    };
    let mut linhas = vec![
        rotulo_valor("hostname", &hostname),
        rotulo_valor("taxa", &format!("{} msg/min", app.sessao.por_minuto(&ip))),
        rotulo_valor("grupo", app.sessao.grupo(&ip).unwrap_or("(sem nome)")),
        Line::raw(""),
    ];
    let sugestoes: Vec<_> = app.sessao.sugestoes_de(&ip).collect();
    if sugestoes.is_empty() {
        linhas.push(Line::styled(
            "Nenhum outro IP parecido (frases ou hostname).",
            tema::apagado(),
        ));
        return linhas;
    }
    for (i, s) in sugestoes.iter().enumerate() {
        let outro = s.outro(&ip);
        let grupo = app
            .sessao
            .grupo(outro)
            .map_or_else(String::new, |n| format!(" [{n}]"));
        let dica = if i == 0 { "  (s junta)" } else { "" };
        linhas.push(Line::from(vec![
            Span::styled(
                format!("≈ {}{grupo}", app.sessao.rotulo_ip(outro)),
                Style::default()
                    .fg(tema::ACENTO)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(dica, tema::apagado()),
        ]));
        linhas.push(Line::raw(format!("  {}", s.motivo())));
        for (deste, daquele, similaridade) in s.frases_de(&ip) {
            linhas.push(Line::styled(
                format!("  {:.0}%", similaridade * 100.0),
                Style::default().fg(tema::SECUNDARIA),
            ));
            linhas.push(Line::raw(format!("    este:  {deste}")));
            linhas.push(Line::raw(format!("    outro: {daquele}")));
        }
        linhas.push(Line::raw(""));
    }
    linhas
}

fn rotulo_valor(rotulo: &str, valor: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("{rotulo:<9}"), tema::apagado()),
        Span::raw(valor.to_string()),
    ])
}

fn graficos(f: &mut Frame, app: &App, area: Rect) {
    let paineis = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(27),
            Constraint::Percentage(27),
            Constraint::Percentage(27),
            Constraint::Min(20),
        ])
        .split(area);
    let h = &app.historico;

    grafico(
        f,
        paineis[0],
        &format!("cpu {:.1}%", h.cpu.ultimo()),
        &h.cpu,
        tema::ACENTO,
        |v| format!("{v:.0}%"),
    );
    grafico(
        f,
        paineis[1],
        &format!("memória {:.0} MB", h.memoria.ultimo()),
        &h.memoria,
        tema::SECUNDARIA,
        |v| format!("{v:.0} MB"),
    );
    grafico(
        f,
        paineis[2],
        &format!(
            "rx {:.0} msg/s · {}/s",
            h.mensagens.ultimo(),
            humano(h.bytes.ultimo() as u64)
        ),
        &h.mensagens,
        tema::SUCESSO,
        |v| format!("{v:.0}"),
    );

    let filtro = app.filtro_captura.as_deref().unwrap_or("todos");
    let captura = vec![
        rotulo_valor("porta", &app.porta_captura.to_string()),
        rotulo_valor("filtro", filtro),
        rotulo_valor("csv", &app.nome_csv),
        rotulo_valor("grupos", &app.sessao.grupos().len().to_string()),
    ];
    f.render_widget(
        Paragraph::new(captura).block(bloco("captura", false)),
        paineis[3],
    );
}

/// Gráfico de linha em braille dos últimos [`AMOSTRAS`] segundos.
fn grafico(
    f: &mut Frame,
    area: Rect,
    titulo: &str,
    serie: &Serie,
    cor: ratatui::style::Color,
    rotulo: impl Fn(f64) -> String,
) {
    let pontos = serie.pontos();
    let maximo = serie.maximo().max(1.0) * 1.2;
    let dados = Dataset::default()
        .marker(Marker::Braille)
        .graph_type(GraphType::Line)
        .style(Style::default().fg(cor))
        .data(&pontos);
    let grafico = Chart::new(vec![dados])
        .block(bloco(titulo, false))
        .x_axis(Axis::default().bounds([0.0, (AMOSTRAS - 1) as f64]))
        .y_axis(
            Axis::default()
                .bounds([0.0, maximo])
                .labels([
                    Span::styled("0", tema::apagado()),
                    Span::styled(rotulo(maximo), Style::default().fg(tema::ALERTA)),
                ])
                .style(tema::apagado()),
        );
    f.render_widget(grafico, area);
}

fn rodape(f: &mut Frame, app: &App, area: Rect) {
    if let Some(nome) = &app.editando_nome {
        f.render_widget(
            Paragraph::new(format!(
                " Nome do grupo: {nome}_     Enter: salvar     Esc: cancelar"
            ))
            .style(
                Style::default()
                    .fg(ratatui::style::Color::Black)
                    .bg(tema::ALERTA),
            ),
            area,
        );
        return;
    }
    let atalhos = [
        ("Tab", "coluna"),
        ("↑↓", "navegar"),
        ("←→/1-6", "aba"),
        ("PgUp/PgDn", "rolar"),
        ("Enter", "nomear IP"),
        ("s", "juntar"),
        ("d", "dossiê"),
        ("v", "modo simples"),
        ("Esc", "parar"),
    ];
    crate::ui::rodape_com_versao(f, area, &atalhos, &app.status);
}
