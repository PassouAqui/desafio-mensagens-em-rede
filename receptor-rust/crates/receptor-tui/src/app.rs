//! Estado da aplicação e reação às teclas.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crossterm::event::KeyCode;

use receptor_core::armazenamento::{gravar_identificacoes, Csv};
use receptor_core::captura::{criar_socket, escutar};
use receptor_core::config::Config;
use receptor_core::mensagem::{Mensagem, Tipo};
use receptor_core::recursos::{Monitor, Uso};

/// Tela atual da interface.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tela {
    Config,
    Capturando,
}

/// Campo selecionado na tela de configuração.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Campo {
    Porta,
    Saida,
    Filtro,
}

/// Uma frase distinta recebida de um IP, com contagem e último horário.
pub struct FraseAgrupada {
    pub texto: String,
    pub tipo: Tipo,
    pub vezes: u32,
    pub ultimo: String,
}

pub struct App {
    pub tela: Tela,
    pub campo: Campo,
    pub buf_porta: String,
    pub buf_saida: String,
    pub buf_filtro: String,
    pub offset_horas: i64,

    pub grupos: BTreeMap<String, Vec<FraseAgrupada>>,
    pub total: u64,
    pub status: String,

    /// Índice do IP selecionado na coluna da esquerda.
    pub ip_sel: usize,
    /// Rolagem da coluna de frases (direita).
    pub scroll: u16,
    /// IP -> nome do grupo que a equipe deduziu.
    pub identificacoes: BTreeMap<String, String>,
    /// Quando `Some`, a equipe está digitando o nome do grupo selecionado.
    pub editando_nome: Option<String>,
    /// Liga os ícones Nerd Font (desligado = símbolos simples que funcionam em qualquer terminal).
    pub nerd: bool,
    /// Última leitura de CPU/memória, mostrada no painel.
    pub uso: Uso,
    /// Caminhos absolutos onde os CSVs estão sendo gravados (mostrado na tela).
    pub info_salvamento: String,

    // Recursos vivos durante a captura.
    rx: Option<Receiver<Mensagem>>,
    parar: Option<Arc<AtomicBool>>,
    handle: Option<JoinHandle<()>>,
    csv: Option<Csv>,
    caminho_ident: Option<PathBuf>,

    // Medição de recursos (atualizada ~1x por segundo).
    monitor: Monitor,
    ultimo_recursos: Instant,
}

impl App {
    pub fn new() -> Self {
        let padrao = Config::default();
        Self {
            tela: Tela::Config,
            campo: Campo::Porta,
            buf_porta: padrao.porta.to_string(),
            buf_saida: padrao.saida.to_string_lossy().into_owned(),
            buf_filtro: String::new(),
            offset_horas: padrao.offset_horas,
            grupos: BTreeMap::new(),
            total: 0,
            status: String::from("Configure e pressione Enter para iniciar a captura."),
            ip_sel: 0,
            scroll: 0,
            identificacoes: BTreeMap::new(),
            editando_nome: None,
            nerd: false,
            uso: Uso::default(),
            info_salvamento: String::new(),
            rx: None,
            parar: None,
            handle: None,
            csv: None,
            caminho_ident: None,
            monitor: Monitor::novo(),
            ultimo_recursos: Instant::now(),
        }
    }

    /// Atualiza a leitura de CPU/memória, no máximo uma vez por segundo.
    pub fn tick_recursos(&mut self) {
        if self.ultimo_recursos.elapsed() >= Duration::from_secs(1) {
            self.uso = self.monitor.atualizar();
            self.ultimo_recursos = Instant::now();
        }
    }

    /// Reage a uma tecla. Retorna `true` quando o programa deve encerrar.
    pub fn on_key(&mut self, code: KeyCode) -> bool {
        // Enquanto digita o nome de um grupo, o teclado é todo do campo de texto.
        if self.editando_nome.is_some() {
            self.tecla_editando_nome(code);
            return false;
        }
        match self.tela {
            Tela::Config => self.tecla_config(code),
            Tela::Capturando => self.tecla_captura(code),
        }
    }

    fn tecla_config(&mut self, code: KeyCode) -> bool {
        match code {
            KeyCode::Esc => return true,
            KeyCode::Enter => self.iniciar_captura(),
            KeyCode::Up => {
                self.campo = match self.campo {
                    Campo::Porta => Campo::Filtro,
                    Campo::Saida => Campo::Porta,
                    Campo::Filtro => Campo::Saida,
                }
            }
            KeyCode::Down | KeyCode::Tab => {
                self.campo = match self.campo {
                    Campo::Porta => Campo::Saida,
                    Campo::Saida => Campo::Filtro,
                    Campo::Filtro => Campo::Porta,
                }
            }
            KeyCode::Backspace => {
                self.buffer_atual().pop();
            }
            KeyCode::Char(c) => {
                self.buffer_atual().push(c);
            }
            _ => {}
        }
        false
    }

    fn tecla_captura(&mut self, code: KeyCode) -> bool {
        match code {
            KeyCode::Esc => {
                self.parar_captura();
                self.tela = Tela::Config;
                self.status = String::from("Captura parada. Ajuste e Enter para reiniciar.");
            }
            KeyCode::Up => {
                self.ip_sel = self.ip_sel.saturating_sub(1);
                self.scroll = 0;
            }
            KeyCode::Down => {
                let ultimo = self.grupos.len().saturating_sub(1);
                if self.ip_sel < ultimo {
                    self.ip_sel += 1;
                }
                self.scroll = 0;
            }
            KeyCode::PageUp => self.scroll = self.scroll.saturating_sub(5),
            KeyCode::PageDown => {
                let max = self.linhas_do_ip_selecionado();
                self.scroll = (self.scroll + 5).min(max);
            }
            KeyCode::Enter => {
                // Começa a nomear o grupo selecionado (pré-preenche se já tinha nome).
                if let Some(ip) = self.ip_selecionado() {
                    let atual = self.identificacoes.get(&ip).cloned().unwrap_or_default();
                    self.editando_nome = Some(atual);
                    self.status =
                        String::from("Digite o nome do grupo e Enter para salvar (Esc cancela).");
                }
            }
            KeyCode::Char('i') | KeyCode::Char('I') => self.nerd = !self.nerd,
            _ => {}
        }
        false
    }

    fn tecla_editando_nome(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc => {
                self.editando_nome = None;
                self.status = String::from("Identificação cancelada.");
            }
            KeyCode::Enter => {
                let nome = self.editando_nome.take().unwrap_or_default();
                if let Some(ip) = self.ip_selecionado() {
                    let nome = nome.trim().to_string();
                    if nome.is_empty() {
                        self.identificacoes.remove(&ip);
                        self.status = format!("Identificação de {ip} removida.");
                    } else {
                        self.identificacoes.insert(ip.clone(), nome.clone());
                        self.status = format!("{ip} identificado como \"{nome}\".");
                    }
                    self.salvar_identificacoes();
                }
            }
            KeyCode::Backspace => {
                if let Some(buf) = &mut self.editando_nome {
                    buf.pop();
                }
            }
            KeyCode::Char(c) => {
                if let Some(buf) = &mut self.editando_nome {
                    buf.push(c);
                }
            }
            _ => {}
        }
    }

    fn buffer_atual(&mut self) -> &mut String {
        match self.campo {
            Campo::Porta => &mut self.buf_porta,
            Campo::Saida => &mut self.buf_saida,
            Campo::Filtro => &mut self.buf_filtro,
        }
    }

    /// IP atualmente selecionado na lista (ordenada) de grupos.
    pub fn ip_selecionado(&self) -> Option<String> {
        self.grupos.keys().nth(self.ip_sel).cloned()
    }

    /// Quantas linhas de frases o IP selecionado tem (para limitar a rolagem).
    fn linhas_do_ip_selecionado(&self) -> u16 {
        self.ip_selecionado()
            .and_then(|ip| self.grupos.get(&ip))
            .map(|v| v.len() as u16)
            .unwrap_or(0)
    }

    fn iniciar_captura(&mut self) {
        let porta: u16 = match self.buf_porta.trim().parse() {
            Ok(p) if p > 0 => p,
            _ => {
                self.status = String::from("Porta inválida (use um número de 1 a 65535).");
                return;
            }
        };
        let saida = PathBuf::from(self.buf_saida.trim());
        if saida.as_os_str().is_empty() {
            self.status = String::from("Informe um caminho de arquivo de saída.");
            return;
        }
        let filtro = {
            let f = self.buf_filtro.trim();
            if f.is_empty() {
                None
            } else {
                Some(f.to_string())
            }
        };
        let config = Config {
            porta,
            saida: saida.clone(),
            filtro_ip: filtro,
            offset_horas: self.offset_horas,
        };

        // Abre o socket AQUI para poder reportar erro de permissão na própria tela.
        let socket = match criar_socket(porta) {
            Ok(s) => s,
            Err(e) => {
                self.status = format!(
                    "{e}. A porta 80 precisa de sudo/administrador — ou use outra porta para testar."
                );
                return;
            }
        };
        let csv = match Csv::novo(&saida) {
            Ok(c) => c,
            Err(e) => {
                self.status = format!("{e}");
                return;
            }
        };

        // Arquivo das identificações: <saida>_identificacoes.csv.
        let stem = saida
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| String::from("saida"));
        let caminho_ident = saida.with_file_name(format!("{stem}_identificacoes.csv"));

        let (tx, rx) = mpsc::channel();
        let parar = Arc::new(AtomicBool::new(false));
        let parar_thread = parar.clone();
        let config_thread = config.clone();
        let handle = thread::spawn(move || {
            // Um erro fatal de socket encerra o laço; a UI para de receber.
            let _ = escutar(socket, config_thread, tx, parar_thread);
        });

        self.rx = Some(rx);
        self.parar = Some(parar);
        self.handle = Some(handle);
        self.csv = Some(csv);
        // Caminhos absolutos, para a tela mostrar exatamente onde está salvando.
        let abs = std::path::absolute(&saida).unwrap_or_else(|_| saida.clone());
        let abs_ident =
            std::path::absolute(&caminho_ident).unwrap_or_else(|_| caminho_ident.clone());
        self.info_salvamento = format!(
            "Salvando em: {}   |   Identificações: {}",
            abs.display(),
            abs_ident.display()
        );
        self.caminho_ident = Some(caminho_ident);
        self.grupos.clear();
        self.identificacoes.clear();
        self.total = 0;
        self.ip_sel = 0;
        self.scroll = 0;
        self.status = String::from("Capturando... selecione um grupo e Enter para identificar.");
        self.tela = Tela::Capturando;
    }

    /// Para a thread de captura e libera os recursos.
    pub fn parar_captura(&mut self) {
        if let Some(p) = &self.parar {
            p.store(true, Ordering::Relaxed);
        }
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        self.rx = None;
        self.parar = None;
        self.csv = None;
    }

    /// Pega as mensagens novas do canal (sem bloquear), grava e agrupa por IP.
    pub fn drenar(&mut self) {
        let novas: Vec<Mensagem> = match &self.rx {
            Some(rx) => rx.try_iter().collect(),
            None => return,
        };
        for m in novas {
            self.total += 1;
            if let Some(csv) = &mut self.csv {
                let _ = csv.gravar(&m);
            }
            let lista = self.grupos.entry(m.ip_origem.clone()).or_default();
            if let Some(pos) = lista.iter().position(|f| f.texto == m.texto) {
                lista[pos].vezes += 1;
                lista[pos].ultimo = m.horario;
            } else {
                lista.push(FraseAgrupada {
                    texto: m.texto,
                    tipo: m.tipo,
                    vezes: 1,
                    ultimo: m.horario,
                });
            }
        }
        // Mantém a seleção dentro dos limites quando novos IPs aparecem.
        let ultimo = self.grupos.len().saturating_sub(1);
        if self.ip_sel > ultimo {
            self.ip_sel = ultimo;
        }
    }

    fn salvar_identificacoes(&self) {
        if let Some(p) = &self.caminho_ident {
            let _ = gravar_identificacoes(p, &self.identificacoes);
        }
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn app_com_grupo() -> App {
        let mut a = App::new();
        a.tela = Tela::Capturando;
        a.grupos.insert(
            "192.168.0.9".to_string(),
            vec![FraseAgrupada {
                texto: "oi".to_string(),
                tipo: Tipo::Frase,
                vezes: 1,
                ultimo: "x".to_string(),
            }],
        );
        a
    }

    #[test]
    fn identifica_o_grupo_selecionado() {
        let mut a = app_com_grupo();
        assert!(!a.on_key(KeyCode::Enter)); // entra no modo de nomear
        assert!(a.editando_nome.is_some());
        for c in "Banco Master".chars() {
            a.on_key(KeyCode::Char(c));
        }
        a.on_key(KeyCode::Enter); // salva
        assert_eq!(
            a.identificacoes.get("192.168.0.9").map(String::as_str),
            Some("Banco Master")
        );
        assert!(a.editando_nome.is_none());
    }

    #[test]
    fn esc_cancela_a_identificacao() {
        let mut a = app_com_grupo();
        a.on_key(KeyCode::Enter);
        a.on_key(KeyCode::Char('X'));
        a.on_key(KeyCode::Esc);
        assert!(a.editando_nome.is_none());
        assert!(a.identificacoes.is_empty());
    }

    #[test]
    fn tecla_i_alterna_icones() {
        let mut a = app_com_grupo();
        assert!(!a.nerd);
        a.on_key(KeyCode::Char('i'));
        assert!(a.nerd);
    }
}
