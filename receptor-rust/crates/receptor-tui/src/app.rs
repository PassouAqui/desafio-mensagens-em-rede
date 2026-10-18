//! Estado da aplicação e reação às teclas.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use crossterm::event::KeyCode;

use receptor_core::armazenamento::Csv;
use receptor_core::captura::{criar_socket, escutar};
use receptor_core::config::Config;
use receptor_core::mensagem::{Mensagem, Tipo};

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

    // Recursos vivos durante a captura.
    rx: Option<Receiver<Mensagem>>,
    parar: Option<Arc<AtomicBool>>,
    handle: Option<JoinHandle<()>>,
    csv: Option<Csv>,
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
            rx: None,
            parar: None,
            handle: None,
            csv: None,
        }
    }

    /// Reage a uma tecla. Retorna `true` quando o programa deve encerrar.
    pub fn on_key(&mut self, code: KeyCode) -> bool {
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
            KeyCode::Char('q') => return true,
            KeyCode::Esc | KeyCode::Char('c') => {
                self.parar_captura();
                self.tela = Tela::Config;
                self.status = String::from("Captura parada. Ajuste e Enter para reiniciar.");
            }
            _ => {}
        }
        false
    }

    fn buffer_atual(&mut self) -> &mut String {
        match self.campo {
            Campo::Porta => &mut self.buf_porta,
            Campo::Saida => &mut self.buf_saida,
            Campo::Filtro => &mut self.buf_filtro,
        }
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
                    "Não consegui escutar a porta {porta}: {e}. A porta 80 precisa de \
                     sudo/administrador — ou use outra porta para testar."
                );
                return;
            }
        };
        let csv = match Csv::novo(&saida) {
            Ok(c) => c,
            Err(e) => {
                self.status = format!("Erro ao abrir o CSV: {e}");
                return;
            }
        };

        let (tx, rx) = mpsc::channel();
        let parar = Arc::new(AtomicBool::new(false));
        let parar_thread = parar.clone();
        let config_thread = config.clone();
        let handle = thread::spawn(move || escutar(socket, config_thread, tx, parar_thread));

        self.rx = Some(rx);
        self.parar = Some(parar);
        self.handle = Some(handle);
        self.csv = Some(csv);
        self.grupos.clear();
        self.total = 0;
        self.status = format!("Capturando na porta {porta}.  Esc/c = voltar   q = sair");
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
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}
