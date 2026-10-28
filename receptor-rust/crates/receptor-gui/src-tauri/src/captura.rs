//! Captura no backend da GUI: comandos chamados pela janela e threads que
//! recebem, agrupam e gravam as mensagens.
//!
//! A janela não recebe uma notificação por mensagem: a cada [`LOTE`] chega um
//! evento `mensagens` só com as linhas que mudaram, para aguentar inundação.
//! O detalhe completo de uma mensagem (hex, JSON, alertas) é pedido sob demanda.
//! Uma vez por segundo chega o evento `origens`, com o hostname, a taxa, o
//! grupo e a sugestão de mesmo grupo de cada IP.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use receptor_core::armazenamento::{gravar_identificacoes, Csv};
use receptor_core::captura::{criar_socket, escutar};
use receptor_core::config::Config;
use receptor_core::dossie;
use receptor_core::formato::{hexdump, json_formatado};
use receptor_core::hostname::{Hostname, Resolvedor};
use receptor_core::mensagem::{Mensagem, Tipo};
use receptor_core::recursos::Monitor;
use receptor_core::sessao::{self as sessao_core, MensagemAgrupada, Sessao};
use receptor_core::tempo::horario_iso;

/// De quanto em quanto tempo a janela recebe as mensagens novas.
const LOTE: Duration = Duration::from_millis(250);
/// Bytes por linha do hexdump enviado à janela.
const BYTES_POR_LINHA: usize = 16;

/// Estado compartilhado entre os comandos e as threads de captura.
#[derive(Default)]
pub struct Estado {
    /// Dados da última captura. Continuam disponíveis depois de parar, para
    /// navegar, nomear IPs e gerar o dossiê.
    dados: Mutex<Option<Dados>>,
    /// Threads da captura em andamento (`None` = parado).
    ativa: Mutex<Option<Ativa>>,
}

struct Dados {
    /// Porta, filtro e caminhos da captura, para a janela se remontar.
    info: InfoCaptura,
    sessao: Sessao,
    /// `None` depois de parar (o arquivo é fechado).
    csv: Option<Csv>,
    caminho_ident: PathBuf,
    caminho_dossie: PathBuf,
    inicio: String,
    offset_horas: i64,
}

struct Ativa {
    parar: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

impl Estado {
    fn dados(&self) -> MutexGuard<'_, Option<Dados>> {
        self.dados.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// O que a janela manda para iniciar.
#[derive(Deserialize)]
pub struct ConfigCaptura {
    pub porta: u16,
    pub saida: String,
    pub filtro: String,
}

/// O que a janela recebe ao iniciar (e de novo no `resumo`, se recarregar).
#[derive(Serialize, Clone)]
pub struct InfoCaptura {
    pub porta: u16,
    pub filtro: Option<String>,
    pub csv: String,
    pub identificacoes: String,
    pub dossie: String,
    pub inicio: String,
}

/// Uma linha da coluna de mensagens.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ResumoMensagem {
    pub ip: String,
    pub indice: usize,
    pub texto: String,
    pub bruto: bool,
    pub alertas: Vec<String>,
    pub vezes: u32,
    pub ultimo: String,
}

/// Evento `mensagens`: o que mudou desde o último lote.
#[derive(Serialize, Clone)]
pub struct Lote {
    pub total: u64,
    pub com_alerta: usize,
    pub atualizadas: Vec<ResumoMensagem>,
    /// Preenchido se a gravação do CSV falhou (mensagens podem faltar no arquivo).
    pub erro_csv: Option<String>,
}

/// Evento `recursos`, uma vez por segundo.
#[derive(Serialize, Clone)]
pub struct Recursos {
    pub cpu_processo: f32,
    /// Memória real do processo do receptor (a que o monitor do sistema mostra).
    pub memoria_processo: u64,
    /// Memória real do WebView que desenha a janela (soma dos processos filhos).
    /// `null` no macOS, onde o WebKit não roda como filho do app.
    pub memoria_janela: Option<u64>,
    pub cpu_sistema: f32,
    pub memoria_usada: u64,
    pub memoria_total: u64,
    pub mensagens_por_segundo: u64,
    pub bytes_por_segundo: u64,
}

/// Estado completo, para a janela se montar (ou remontar depois de recarregar).
#[derive(Serialize)]
pub struct Resumo {
    /// `None` se ainda não houve captura.
    pub info: Option<InfoCaptura>,
    pub total: u64,
    pub com_alerta: usize,
    pub capturando: bool,
    pub grupos: Vec<GrupoResumo>,
}

#[derive(Serialize)]
pub struct GrupoResumo {
    pub ip: String,
    pub nome: Option<String>,
    pub mensagens: Vec<ResumoMensagem>,
}

/// O que muda num IP sem chegar mensagem nova (evento `origens`).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Origem {
    pub ip: String,
    pub hostname: Option<String>,
    /// Mensagens no último minuto.
    pub por_minuto: usize,
    /// Nome do grupo, se identificado.
    pub grupo: Option<String>,
    /// IP da sugestão mais forte de mesmo grupo, se houver.
    pub parecido_com: Option<String>,
}

/// Aba "Parecidos": hostname do IP e os IPs que parecem ser do mesmo grupo.
#[derive(Serialize, Debug)]
pub struct Parecidos {
    pub hostname: Option<String>,
    /// Por onde o hostname foi descoberto (NetBIOS, mDNS, DNS reverso).
    pub fonte: Option<String>,
    pub por_minuto: usize,
    pub grupo: Option<String>,
    pub sugestoes: Vec<SugestaoResumo>,
}

#[derive(Serialize, Debug)]
pub struct SugestaoResumo {
    pub outro: String,
    pub outro_hostname: Option<String>,
    pub outro_grupo: Option<String>,
    pub motivo: String,
    pub frases: Vec<FrasesParecidas>,
}

#[derive(Serialize, Debug)]
pub struct FrasesParecidas {
    /// A frase deste IP e a do outro.
    pub deste: String,
    pub daquele: String,
    pub similaridade: f32,
}

/// Resposta do comando `juntar` (ver [`sessao_core::Juntar`]).
#[derive(Serialize, Debug, PartialEq)]
#[serde(tag = "resultado", rename_all = "snake_case")]
pub enum Juntar {
    Feito { nome: String, ip_nomeado: String },
    SemNome,
    Conflito { nome_a: String, nome_b: String },
}

/// Tudo sobre uma mensagem, para as abas do detalhe.
#[derive(Serialize, Debug)]
pub struct Detalhe {
    pub texto: String,
    pub tipo: String,
    pub bruto: bool,
    pub hex: Vec<String>,
    pub json: Option<Vec<String>>,
    pub alertas: Vec<AlertaDetalhe>,
    pub origem: String,
    pub tamanho: usize,
    pub vezes: u32,
    pub primeiro: String,
    pub ultimo: String,
    /// Últimas chegadas, da mais recente para a mais antiga.
    pub horarios: Vec<String>,
}

#[derive(Serialize, Debug)]
pub struct AlertaDetalhe {
    pub rotulo: String,
    pub descricao: String,
}

pub fn resumo_de(ip: &str, indice: usize, m: &MensagemAgrupada) -> ResumoMensagem {
    ResumoMensagem {
        ip: ip.to_string(),
        indice,
        texto: m.texto.clone(),
        bruto: m.tipo == Tipo::Bruto,
        alertas: m.alertas.iter().map(|a| a.rotulo()).collect(),
        vezes: m.vezes,
        ultimo: m.ultimo.clone(),
    }
}

pub fn detalhe_de(m: &MensagemAgrupada) -> Detalhe {
    Detalhe {
        texto: m.texto.clone(),
        tipo: m.tipo.rotulo().to_string(),
        bruto: m.tipo == Tipo::Bruto,
        hex: hexdump(&m.payload, BYTES_POR_LINHA),
        json: json_formatado(&m.payload),
        alertas: m
            .alertas
            .iter()
            .map(|a| AlertaDetalhe {
                rotulo: a.rotulo(),
                descricao: a.descricao(),
            })
            .collect(),
        origem: m.origem.clone(),
        tamanho: m.payload.len(),
        vezes: m.vezes,
        primeiro: m.primeiro.clone(),
        ultimo: m.ultimo.clone(),
        horarios: m.horarios.iter().rev().cloned().collect(),
    }
}

/// Hostname, taxa, grupo e sugestão de cada IP.
pub fn origens_de(s: &Sessao) -> Vec<Origem> {
    s.por_ip
        .keys()
        .map(|ip| Origem {
            ip: ip.clone(),
            hostname: s.hostname(ip).map(str::to_string),
            por_minuto: s.por_minuto(ip),
            grupo: s.grupo(ip).map(str::to_string),
            parecido_com: s.sugestoes_de(ip).next().map(|x| x.outro(ip).to_string()),
        })
        .collect()
}

pub fn parecidos_de(s: &Sessao, ip: &str) -> Parecidos {
    let hostname = s.hostnames.get(ip);
    Parecidos {
        hostname: hostname.map(|h| h.nome.clone()),
        fonte: hostname.map(|h| h.fonte.rotulo().to_string()),
        por_minuto: s.por_minuto(ip),
        grupo: s.grupo(ip).map(str::to_string),
        sugestoes: s
            .sugestoes_de(ip)
            .map(|x| {
                let outro = x.outro(ip);
                SugestaoResumo {
                    outro: outro.to_string(),
                    outro_hostname: s.hostname(outro).map(str::to_string),
                    outro_grupo: s.grupo(outro).map(str::to_string),
                    motivo: x.motivo(),
                    frases: x
                        .frases_de(ip)
                        .into_iter()
                        .map(|(deste, daquele, similaridade)| FrasesParecidas {
                            deste: deste.to_string(),
                            daquele: daquele.to_string(),
                            similaridade,
                        })
                        .collect(),
                }
            })
            .collect(),
    }
}

fn caminho_absoluto(p: &Path) -> String {
    std::path::absolute(p)
        .unwrap_or_else(|_| p.to_path_buf())
        .display()
        .to_string()
}

#[tauri::command]
pub fn iniciar_captura(
    app: AppHandle,
    estado: State<'_, Estado>,
    config: ConfigCaptura,
) -> Result<InfoCaptura, String> {
    parar(&estado);

    if config.porta == 0 {
        return Err("Porta inválida (use um número de 1 a 65535).".into());
    }
    let mut saida = PathBuf::from(config.saida.trim());
    if saida.as_os_str().is_empty() {
        return Err("Informe um nome de arquivo de saída.".into());
    }
    // Só deixa mudar o nome: a extensão é sempre .csv.
    saida.set_extension("csv");
    // Um app aberto pelo Finder/menu roda com a pasta atual em "/", onde não
    // dá para gravar: caminho relativo vai para Documentos/Receptor.
    if saida.is_relative() {
        let base = app
            .path()
            .document_dir()
            .map_err(|e| format!("não achei a pasta Documentos: {e}"))?
            .join("Receptor");
        std::fs::create_dir_all(&base)
            .map_err(|e| format!("não consegui criar {}: {e}", base.display()))?;
        saida = base.join(saida);
    }
    let filtro = Some(config.filtro.trim().to_string()).filter(|f| !f.is_empty());
    let padrao = Config::default();
    let config_core = Config {
        porta: config.porta,
        saida: saida.clone(),
        filtro_ip: filtro.clone(),
        offset_horas: padrao.offset_horas,
    };

    let socket = criar_socket(config.porta).map_err(|e| {
        format!("{e}. Portas abaixo de 1024 (como a 80) podem exigir administrador; para testar, use uma porta alta como 9090.")
    })?;
    let csv = Csv::novo(&saida).map_err(|e| e.to_string())?;

    let stem = saida
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| String::from("saida"));
    let caminho_ident = saida.with_file_name(format!("{stem}_identificacoes.csv"));
    let caminho_dossie = saida.with_file_name(format!("{stem}_dossie.pdf"));
    let inicio = horario_iso(padrao.offset_horas);
    let info = InfoCaptura {
        porta: config.porta,
        filtro,
        csv: caminho_absoluto(&saida),
        identificacoes: caminho_absoluto(&caminho_ident),
        dossie: caminho_absoluto(&caminho_dossie),
        inicio: inicio.clone(),
    };

    *estado.dados() = Some(Dados {
        info: info.clone(),
        sessao: Sessao::default(),
        csv: Some(csv),
        caminho_ident,
        caminho_dossie,
        inicio,
        offset_horas: padrao.offset_horas,
    });

    let (tx, rx) = mpsc::channel();
    let parar_flag = Arc::new(AtomicBool::new(false));
    let trafego = Arc::new(Trafego::default());
    let (resolvedor, rx_hostnames) = Resolvedor::novo();
    let threads = vec![
        {
            let parar = parar_flag.clone();
            thread::spawn(move || {
                let _ = escutar(socket, config_core, tx, parar);
            })
        },
        {
            let app = app.clone();
            let trafego = trafego.clone();
            thread::spawn(move || processar(app, rx, resolvedor, trafego))
        },
        {
            let parar = parar_flag.clone();
            thread::spawn(move || a_cada_segundo(app, parar, rx_hostnames, trafego))
        },
    ];
    *estado.ativa.lock().unwrap_or_else(|e| e.into_inner()) = Some(Ativa {
        parar: parar_flag,
        threads,
    });
    Ok(info)
}

#[tauri::command]
pub fn parar_captura(estado: State<'_, Estado>) {
    parar(&estado);
}

/// Para as threads da captura (se houver) e fecha o CSV. Os dados ficam.
fn parar(estado: &Estado) {
    let ativa = estado
        .ativa
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    if let Some(ativa) = ativa {
        ativa.parar.store(true, Ordering::Relaxed);
        // As threads usam o mutex de dados: não segurar nenhum lock aqui.
        for t in ativa.threads {
            let _ = t.join();
        }
    }
    if let Some(dados) = estado.dados().as_mut() {
        dados.csv = None;
    }
}

/// Dá o nome de grupo ao IP e, se `tambem` vier, a esse outro IP também.
#[tauri::command]
pub fn nomear_ip(
    estado: State<'_, Estado>,
    ip: String,
    nome: String,
    tambem: Option<String>,
) -> Result<Option<String>, String> {
    let mut guarda = estado.dados();
    let dados = guarda.as_mut().ok_or("Nenhuma captura ainda.")?;
    let mut ips = vec![ip.as_str()];
    ips.extend(tambem.as_deref());
    let gravado = dados.sessao.nomear_varios(&ips, &nome);
    gravar_identificacoes(&dados.caminho_ident, &dados.sessao).map_err(|e| e.to_string())?;
    Ok(gravado)
}

/// Põe `ip` e `outro` no mesmo grupo, se um deles já tem nome.
#[tauri::command]
pub fn juntar(estado: State<'_, Estado>, ip: String, outro: String) -> Result<Juntar, String> {
    let mut guarda = estado.dados();
    let dados = guarda.as_mut().ok_or("Nenhuma captura ainda.")?;
    let resultado = match dados.sessao.juntar(&ip, &outro) {
        sessao_core::Juntar::Feito { nome, ip_nomeado } => {
            gravar_identificacoes(&dados.caminho_ident, &dados.sessao)
                .map_err(|e| e.to_string())?;
            Juntar::Feito { nome, ip_nomeado }
        }
        sessao_core::Juntar::SemNome => Juntar::SemNome,
        sessao_core::Juntar::Conflito { nome_a, nome_b } => Juntar::Conflito { nome_a, nome_b },
    };
    Ok(resultado)
}

#[tauri::command]
pub fn parecidos(estado: State<'_, Estado>, ip: String) -> Option<Parecidos> {
    let mut guarda = estado.dados();
    let dados = guarda.as_mut()?;
    dados.sessao.atualizar_sugestoes();
    Some(parecidos_de(&dados.sessao, &ip))
}

#[tauri::command]
pub fn gerar_dossie(estado: State<'_, Estado>) -> Result<String, String> {
    let mut guarda = estado.dados();
    let dados = guarda.as_mut().ok_or("Nenhuma captura ainda.")?;
    let conteudo = dados
        .sessao
        .dossie(dados.inicio.clone(), horario_iso(dados.offset_horas));
    dossie::gerar(&dados.caminho_dossie, &conteudo).map_err(|e| e.to_string())?;
    Ok(caminho_absoluto(&dados.caminho_dossie))
}

#[tauri::command]
pub fn detalhe(estado: State<'_, Estado>, ip: String, indice: usize) -> Option<Detalhe> {
    let guarda = estado.dados();
    let m = guarda.as_ref()?.sessao.mensagens(&ip).get(indice)?;
    Some(detalhe_de(m))
}

#[tauri::command]
pub fn resumo(estado: State<'_, Estado>) -> Resumo {
    let capturando = estado
        .ativa
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_some();
    let guarda = estado.dados();
    let Some(dados) = guarda.as_ref() else {
        return Resumo {
            info: None,
            total: 0,
            com_alerta: 0,
            capturando,
            grupos: Vec::new(),
        };
    };
    let s = &dados.sessao;
    Resumo {
        info: Some(dados.info.clone()),
        total: s.total,
        com_alerta: s.com_alerta(),
        capturando,
        grupos: s
            .por_ip
            .iter()
            .map(|(ip, mensagens)| GrupoResumo {
                ip: ip.clone(),
                nome: s.grupo(ip).map(str::to_string),
                mensagens: mensagens
                    .iter()
                    .enumerate()
                    .map(|(i, m)| resumo_de(ip, i, m))
                    .collect(),
            })
            .collect(),
    }
}

/// Contadores de tráfego do segundo atual (zerados a cada leitura).
#[derive(Default)]
struct Trafego {
    mensagens: AtomicU64,
    bytes: AtomicU64,
}

/// Recebe as mensagens da thread de escuta, grava no CSV, agrupa e manda à
/// janela, em lotes; pede o hostname de cada IP novo. Termina quando a escuta
/// para (canal fechado).
fn processar(
    app: AppHandle,
    rx: Receiver<Mensagem>,
    mut resolvedor: Resolvedor,
    trafego: Arc<Trafego>,
) {
    loop {
        let primeira = match rx.recv_timeout(LOTE) {
            Ok(m) => m,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        // Junta o que chegou no intervalo de um lote.
        let limite = Instant::now() + LOTE;
        let mut novas = vec![primeira];
        while let Some(restante) = limite.checked_duration_since(Instant::now()) {
            match rx.recv_timeout(restante) {
                Ok(m) => novas.push(m),
                Err(_) => break,
            }
        }

        let estado = app.state::<Estado>();
        let mut guarda = estado.dados();
        let Some(dados) = guarda.as_mut() else {
            return;
        };
        let mut erro_csv = None;
        // Uma linha por (IP, posição): se o mesmo payload chegou várias vezes no
        // lote, vai só a versão final.
        let mut mudadas: BTreeSet<(String, usize)> = BTreeSet::new();
        for m in novas {
            trafego.mensagens.fetch_add(1, Ordering::Relaxed);
            trafego
                .bytes
                .fetch_add(m.payload.len() as u64, Ordering::Relaxed);
            if let Some(csv) = &mut dados.csv {
                if let Err(e) = csv.gravar(&m) {
                    erro_csv = Some(e.to_string());
                }
            }
            resolvedor.pedir(&m.ip_origem);
            let p = dados.sessao.agrupar(m);
            mudadas.insert((p.ip, p.indice));
        }
        let atualizadas = mudadas
            .into_iter()
            .filter_map(|(ip, i)| {
                let m = dados.sessao.mensagens(&ip).get(i)?;
                Some(resumo_de(&ip, i, m))
            })
            .collect();
        let lote = Lote {
            total: dados.sessao.total,
            com_alerta: dados.sessao.com_alerta(),
            atualizadas,
            erro_csv,
        };
        drop(guarda);
        let _ = app.emit("mensagens", lote);
    }
}

/// Uma vez por segundo: guarda os hostnames que chegaram, recalcula as
/// sugestões e manda à janela as origens, CPU/memória e o tráfego do segundo.
fn a_cada_segundo(
    app: AppHandle,
    parar: Arc<AtomicBool>,
    rx_hostnames: Receiver<(String, Option<Hostname>)>,
    trafego: Arc<Trafego>,
) {
    let mut monitor = Monitor::com_filhos();
    let mut proxima = Instant::now() + Duration::from_secs(1);
    while !parar.load(Ordering::Relaxed) {
        thread::sleep(Duration::from_millis(100));
        if Instant::now() < proxima {
            continue;
        }
        proxima += Duration::from_secs(1);
        let origens = {
            let estado = app.state::<Estado>();
            let mut guarda = estado.dados();
            let Some(dados) = guarda.as_mut() else {
                return;
            };
            let mut novos = false;
            for (ip, hostname) in rx_hostnames.try_iter() {
                novos |= hostname.is_some();
                dados.sessao.definir_hostname(&ip, hostname);
            }
            if novos {
                // O CSV de identificações traz o hostname dos IPs nomeados.
                let _ = gravar_identificacoes(&dados.caminho_ident, &dados.sessao);
            }
            dados.sessao.atualizar_sugestoes();
            origens_de(&dados.sessao)
        };
        let _ = app.emit("origens", origens);
        let uso = monitor.atualizar();
        let _ = app.emit(
            "recursos",
            Recursos {
                cpu_processo: uso.cpu_processo,
                memoria_processo: uso.mem_processo,
                memoria_janela: uso.mem_filhos,
                cpu_sistema: uso.cpu_sistema,
                memoria_usada: uso.mem_usada,
                memoria_total: uso.mem_total,
                mensagens_por_segundo: trafego.mensagens.swap(0, Ordering::Relaxed),
                bytes_por_segundo: trafego.bytes.swap(0, Ordering::Relaxed),
            },
        );
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use receptor_core::mensagem::interpretar;

    fn mensagem(payload: &[u8]) -> Mensagem {
        let i = interpretar(payload);
        Mensagem {
            ip_origem: "10.0.0.1".into(),
            origem: "10.0.0.1:5000".into(),
            payload: payload.to_vec(),
            texto: i.texto,
            tipo: i.tipo,
            alertas: i.alertas,
            horario: "2026-10-19T18:33:44.328-03:00".into(),
        }
    }

    #[test]
    fn resumo_traz_rotulos_e_marca_bruto() {
        let mut s = Sessao::default();
        s.agrupar(mensagem(b"oi "));
        s.agrupar(mensagem(b"   "));
        let r0 = resumo_de("10.0.0.1", 0, &s.mensagens("10.0.0.1")[0]);
        assert_eq!(r0.alertas, ["espacos-nas-pontas"]);
        assert!(!r0.bruto);
        let r1 = resumo_de("10.0.0.1", 1, &s.mensagens("10.0.0.1")[1]);
        assert!(r1.bruto);
    }

    #[test]
    fn origens_e_parecidos_trazem_hostname_grupo_e_frases() {
        use receptor_core::hostname::Fonte;
        let mut s = Sessao::default();
        for (ip, frase) in [
            (
                "10.0.0.1",
                "Quem é mestre das próprias finanças dorme tranquilo",
            ),
            (
                "10.0.0.2",
                "QUEM E MESTRE DAS PROPRIAS FINANCAS DORME TRANQUILO",
            ),
            ("10.0.0.3", "Seu pet merece o melhor banho"),
        ] {
            let mut m = mensagem(frase.as_bytes());
            m.ip_origem = ip.into();
            s.agrupar(m);
        }
        s.definir_hostname(
            "10.0.0.2",
            Some(Hostname {
                nome: "LAB-PC07".into(),
                fonte: Fonte::NetBios,
            }),
        );
        s.nomear("10.0.0.2", "Banco");
        s.atualizar_sugestoes();

        let origens = origens_de(&s);
        assert_eq!(origens.len(), 3);
        assert_eq!(origens[0].parecido_com.as_deref(), Some("10.0.0.2"));
        assert_eq!(origens[1].hostname.as_deref(), Some("LAB-PC07"));
        assert_eq!(origens[1].grupo.as_deref(), Some("Banco"));
        assert_eq!(origens[2].parecido_com, None);
        assert_eq!(origens[0].por_minuto, 1);

        let p = parecidos_de(&s, "10.0.0.1");
        assert_eq!(p.hostname, None);
        assert_eq!(p.sugestoes.len(), 1);
        let sugestao = &p.sugestoes[0];
        assert_eq!(sugestao.outro, "10.0.0.2");
        assert_eq!(sugestao.outro_grupo.as_deref(), Some("Banco"));
        assert_eq!(sugestao.motivo, "1 frase parecida");
        assert!(sugestao.frases[0].deste.starts_with("Quem é"));
        assert_eq!(
            parecidos_de(&s, "10.0.0.2").fonte.as_deref(),
            Some("NetBIOS")
        );
    }

    #[test]
    fn juntar_vira_json_com_o_resultado() {
        let feito = Juntar::Feito {
            nome: "Banco".into(),
            ip_nomeado: "10.0.0.1".into(),
        };
        assert_eq!(
            serde_json::to_string(&feito).unwrap(),
            r#"{"resultado":"feito","nome":"Banco","ip_nomeado":"10.0.0.1"}"#
        );
        assert_eq!(
            serde_json::to_string(&Juntar::SemNome).unwrap(),
            r#"{"resultado":"sem_nome"}"#
        );
    }

    #[test]
    fn detalhe_traz_hex_json_alertas_e_horarios_do_mais_recente() {
        let mut s = Sessao::default();
        let mut m = mensagem(br#"{"frase":"oi","pista":"x"}"#);
        s.agrupar(m.clone());
        m.horario = "segunda".into();
        s.agrupar(m);
        let d = detalhe_de(&s.mensagens("10.0.0.1")[0]);
        assert_eq!(d.texto, "oi");
        assert_eq!(d.hex[0].get(..4), Some("0000"));
        assert_eq!(d.json.as_ref().map(Vec::len), Some(4));
        assert_eq!(d.alertas[0].rotulo, "json-campos-extras(pista)");
        assert!(d.alertas[0].descricao.contains("pista"));
        assert_eq!(d.vezes, 2);
        assert_eq!(d.horarios[0], "segunda");
    }
}
