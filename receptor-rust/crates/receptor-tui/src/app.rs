//! Estado da aplicação e reação às teclas.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crossterm::event::KeyCode;

use receptor_core::armazenamento::{gravar_identificacoes, Csv};
use receptor_core::captura::{criar_socket, escutar};
use receptor_core::config::Config;
use receptor_core::dossie::{self, Dossie, FraseDossie, GrupoDossie};
use receptor_core::emissor;
use receptor_core::mensagem::{rotulos, Alerta, Mensagem, Tipo};
use receptor_core::recursos::{Monitor, Uso};
use receptor_core::tempo::horario_iso;

use crate::historico::Historico;

/// Tela atual da interface.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tela {
    Config,
    Capturando,
    Emitindo,
}

/// Modo de operação escolhido na configuração.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Modo {
    /// Captura mensagens UDP (o modo da atividade).
    Receptor,
    /// Envia frases de teste por broadcast (só para testar em casa).
    EmissorTeste,
}

/// Quantos horários de chegada cada payload guarda para a aba Info.
const HORARIOS_GUARDADOS: usize = 50;

/// Um payload distinto recebido de um IP, com contagem e horários.
///
/// O agrupamento é pelo payload exato, não pelo texto: dois datagramas que só
/// diferem num campo extra do JSON ou num espaço no fim ficam em linhas
/// separadas. O payload é compartilhado (`Rc`) com o índice [`App::posicoes`].
pub struct FraseAgrupada {
    pub payload: Rc<[u8]>,
    pub texto: String,
    pub tipo: Tipo,
    pub alertas: Vec<Alerta>,
    pub vezes: u32,
    pub primeiro: String,
    pub ultimo: String,
    /// IP:porta de origem da última vez que chegou.
    pub origem: String,
    /// Últimos horários de chegada (no máximo [`HORARIOS_GUARDADOS`]).
    pub horarios: VecDeque<String>,
}

/// Coluna em foco no modo avançado.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Foco {
    Ips,
    Mensagens,
    Detalhe,
}

/// Abas do detalhe da mensagem no modo avançado.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Aba {
    Texto,
    Hex,
    Json,
    Alertas,
    Info,
}

impl Aba {
    pub const TODAS: [Aba; 5] = [Aba::Texto, Aba::Hex, Aba::Json, Aba::Alertas, Aba::Info];

    pub fn titulo(self) -> &'static str {
        match self {
            Aba::Texto => "Texto",
            Aba::Hex => "Hex",
            Aba::Json => "JSON",
            Aba::Alertas => "Alertas",
            Aba::Info => "Info",
        }
    }

    pub fn indice(self) -> usize {
        Aba::TODAS.iter().position(|&a| a == self).unwrap_or(0)
    }

    fn deslocar(self, passo: isize) -> Aba {
        let n = Aba::TODAS.len() as isize;
        Aba::TODAS[(self.indice() as isize + passo).rem_euclid(n) as usize]
    }
}

pub struct App {
    pub tela: Tela,
    pub modo: Modo,
    /// Campo selecionado na configuração: 0 = modo, 1..=3 = campos do modo.
    pub campo: usize,

    // Buffers de texto da configuração.
    pub buf_porta: String,
    pub buf_saida: String,
    pub buf_filtro: String,
    pub buf_endereco: String,
    pub buf_intervalo: String,
    pub buf_frases: String,
    pub offset_horas: i64,

    // Estado do modo receptor.
    pub grupos: BTreeMap<String, Vec<FraseAgrupada>>,
    /// Índice por IP: payload exato -> posição da linha em `grupos`.
    posicoes: HashMap<String, HashMap<Rc<[u8]>, usize>>,
    pub total: u64,
    pub ip_sel: usize,
    pub scroll: u16,
    pub identificacoes: BTreeMap<String, String>,
    pub editando_nome: Option<String>,
    pub info_salvamento: String,
    /// Horário em que a captura começou (para o dossiê).
    pub inicio_captura: String,
    /// Quando a captura começou, para o tempo decorrido no cabeçalho.
    pub inicio_instante: Instant,
    /// Porta e filtro da captura em andamento (painel "captura").
    pub porta_captura: u16,
    pub filtro_captura: Option<String>,
    /// Nome do CSV da captura em andamento.
    pub nome_csv: String,

    // Modo avançado: três colunas (IPs, mensagens, detalhe) e gráficos.
    pub avancado: bool,
    pub foco: Foco,
    /// Mensagem selecionada dentro do IP selecionado.
    pub msg_sel: usize,
    pub aba: Aba,
    pub scroll_detalhe: u16,
    pub historico: Historico,

    // Estado do modo emissor de teste.
    pub enviadas: Vec<String>,
    pub total_enviadas: u64,
    pub destino_emissor: String,

    pub status: String,
    pub uso: Uso,

    // Recursos vivos durante captura/emissão.
    rx: Option<Receiver<Mensagem>>,
    rx_emissor: Option<Receiver<String>>,
    parar: Option<Arc<AtomicBool>>,
    handle: Option<JoinHandle<()>>,
    csv: Option<Csv>,
    caminho_ident: Option<PathBuf>,
    caminho_dossie: Option<PathBuf>,

    monitor: Monitor,
    ultimo_recursos: Instant,
}

impl App {
    pub fn new() -> Self {
        let padrao = Config::default();
        Self {
            tela: Tela::Config,
            modo: Modo::Receptor,
            campo: 0,
            buf_porta: padrao.porta.to_string(),
            buf_saida: padrao.saida.to_string_lossy().into_owned(),
            buf_filtro: String::new(),
            buf_endereco: String::from("255.255.255.255"),
            buf_intervalo: String::from("2"),
            buf_frases: String::new(),
            offset_horas: padrao.offset_horas,
            grupos: BTreeMap::new(),
            posicoes: HashMap::new(),
            total: 0,
            ip_sel: 0,
            scroll: 0,
            identificacoes: BTreeMap::new(),
            editando_nome: None,
            info_salvamento: String::new(),
            inicio_captura: String::new(),
            inicio_instante: Instant::now(),
            porta_captura: padrao.porta,
            filtro_captura: None,
            nome_csv: String::new(),
            avancado: false,
            foco: Foco::Ips,
            msg_sel: 0,
            aba: Aba::Texto,
            scroll_detalhe: 0,
            historico: Historico::default(),
            enviadas: Vec::new(),
            total_enviadas: 0,
            destino_emissor: String::new(),
            status: String::from("Escolha o modo e pressione Enter para começar."),
            uso: Uso::default(),
            rx: None,
            rx_emissor: None,
            parar: None,
            handle: None,
            csv: None,
            caminho_ident: None,
            caminho_dossie: None,
            monitor: Monitor::novo(),
            ultimo_recursos: Instant::now(),
        }
    }

    /// Reage a uma tecla. Retorna `true` quando o programa deve encerrar.
    pub fn on_key(&mut self, code: KeyCode) -> bool {
        if self.editando_nome.is_some() {
            self.tecla_editando_nome(code);
            return false;
        }
        match self.tela {
            Tela::Config => self.tecla_config(code),
            Tela::Capturando => self.tecla_captura(code),
            Tela::Emitindo => self.tecla_emissor(code),
        }
    }

    fn tecla_config(&mut self, code: KeyCode) -> bool {
        match code {
            KeyCode::Esc => return true,
            KeyCode::Enter => {
                if self.modo == Modo::Receptor {
                    self.iniciar_captura();
                } else {
                    self.iniciar_emissor();
                }
            }
            KeyCode::Up => {
                let n = self.num_campos();
                self.campo = (self.campo + n - 1) % n;
            }
            KeyCode::Down | KeyCode::Tab => self.campo = (self.campo + 1) % self.num_campos(),
            KeyCode::Left | KeyCode::Right if self.campo == 0 => self.alternar_modo(),
            KeyCode::Backspace if self.campo > 0 => {
                self.buffer_atual().pop();
            }
            KeyCode::Char(' ') if self.campo == 0 => self.alternar_modo(),
            KeyCode::Char(c) if self.campo > 0 => {
                self.buffer_atual().push(c);
            }
            _ => {}
        }
        false
    }

    fn tecla_captura(&mut self, code: KeyCode) -> bool {
        // Teclas comuns aos dois modos.
        match code {
            KeyCode::Esc => {
                self.voltar_para_config();
                return false;
            }
            KeyCode::Enter => {
                if let Some(ip) = self.ip_selecionado() {
                    let atual = self.identificacoes.get(&ip).cloned().unwrap_or_default();
                    self.editando_nome = Some(atual);
                    self.status =
                        String::from("Digite o nome do grupo e Enter para salvar (Esc cancela).");
                }
                return false;
            }
            KeyCode::Char('d') | KeyCode::Char('D') => {
                self.gerar_dossie();
                return false;
            }
            KeyCode::Char('v') | KeyCode::Char('V') => {
                self.avancado = !self.avancado;
                return false;
            }
            _ => {}
        }
        if self.avancado {
            self.tecla_avancado(code);
        } else {
            self.tecla_simples(code);
        }
        false
    }

    fn tecla_simples(&mut self, code: KeyCode) {
        match code {
            KeyCode::Up => self.mover_ip(-1),
            KeyCode::Down => self.mover_ip(1),
            KeyCode::PageUp => self.scroll = self.scroll.saturating_sub(5),
            KeyCode::PageDown => {
                let max = self.linhas_do_ip_selecionado();
                self.scroll = (self.scroll + 5).min(max);
            }
            _ => {}
        }
    }

    /// Modo avançado: Tab troca a coluna, ↑/↓ andam na coluna em foco e ←/→
    /// (ou 1–5) trocam a aba do detalhe.
    fn tecla_avancado(&mut self, code: KeyCode) {
        match code {
            KeyCode::Tab => {
                self.foco = match self.foco {
                    Foco::Ips => Foco::Mensagens,
                    Foco::Mensagens => Foco::Detalhe,
                    Foco::Detalhe => Foco::Ips,
                }
            }
            KeyCode::BackTab => {
                self.foco = match self.foco {
                    Foco::Ips => Foco::Detalhe,
                    Foco::Mensagens => Foco::Ips,
                    Foco::Detalhe => Foco::Mensagens,
                }
            }
            KeyCode::Left => self.trocar_aba(self.aba.deslocar(-1)),
            KeyCode::Right => self.trocar_aba(self.aba.deslocar(1)),
            KeyCode::Char(c @ '1'..='5') => {
                self.trocar_aba(Aba::TODAS[c as usize - '1' as usize]);
            }
            KeyCode::Up | KeyCode::Down => {
                let passo = if code == KeyCode::Up { -1 } else { 1 };
                match self.foco {
                    Foco::Ips => self.mover_ip(passo),
                    Foco::Mensagens => self.mover_mensagem(passo),
                    Foco::Detalhe => self.rolar_detalhe(passo),
                }
            }
            KeyCode::PageUp => self.rolar_detalhe(-10),
            KeyCode::PageDown => self.rolar_detalhe(10),
            _ => {}
        }
    }

    fn mover_ip(&mut self, passo: isize) {
        let ultimo = self.grupos.len().saturating_sub(1);
        let novo = (self.ip_sel as isize + passo).clamp(0, ultimo as isize) as usize;
        if novo != self.ip_sel {
            self.ip_sel = novo;
            self.msg_sel = 0;
            self.scroll = 0;
            self.scroll_detalhe = 0;
        }
    }

    fn mover_mensagem(&mut self, passo: isize) {
        let total = self.mensagens_do_ip_selecionado().map_or(0, <[_]>::len);
        let ultimo = total.saturating_sub(1);
        let novo = (self.msg_sel as isize + passo).clamp(0, ultimo as isize) as usize;
        if novo != self.msg_sel {
            self.msg_sel = novo;
            self.scroll_detalhe = 0;
        }
    }

    fn rolar_detalhe(&mut self, passo: isize) {
        self.scroll_detalhe =
            (self.scroll_detalhe as isize + passo).clamp(0, u16::MAX as isize) as u16;
    }

    fn trocar_aba(&mut self, aba: Aba) {
        self.aba = aba;
        self.scroll_detalhe = 0;
    }

    /// Monta o dossiê a partir do estado atual e salva em PDF.
    fn gerar_dossie(&mut self) {
        let Some(caminho) = self.caminho_dossie.clone() else {
            return;
        };
        let grupos: Vec<GrupoDossie> = self
            .grupos
            .iter()
            .map(|(ip, frases)| GrupoDossie {
                ip: ip.clone(),
                nome: self.identificacoes.get(ip).cloned(),
                frases: frases
                    .iter()
                    .map(|f| FraseDossie {
                        texto: f.texto.clone(),
                        vezes: f.vezes,
                        ultimo: f.ultimo.clone(),
                        bruto: f.tipo == Tipo::Bruto,
                        alertas: rotulos(&f.alertas),
                    })
                    .collect(),
            })
            .collect();
        let dossie = Dossie {
            inicio: self.inicio_captura.clone(),
            gerado_em: horario_iso(self.offset_horas),
            total_mensagens: self.total,
            grupos,
        };
        match dossie::gerar(&caminho, &dossie) {
            Ok(()) => self.status = format!("Dossiê PDF salvo em {}", caminho.display()),
            Err(e) => self.status = format!("Erro ao gerar o dossiê: {e}"),
        }
    }

    fn tecla_emissor(&mut self, code: KeyCode) -> bool {
        if code == KeyCode::Esc {
            self.voltar_para_config();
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

    /// Número de campos na config: Receptor tem 4 (modo + 3), Emissor 5.
    fn num_campos(&self) -> usize {
        match self.modo {
            Modo::Receptor => 4,
            Modo::EmissorTeste => 5,
        }
    }

    fn alternar_modo(&mut self) {
        self.modo = match self.modo {
            Modo::Receptor => Modo::EmissorTeste,
            Modo::EmissorTeste => Modo::Receptor,
        };
        // Se o campo selecionado não existe no novo modo, volta para o último.
        let max = self.num_campos() - 1;
        if self.campo > max {
            self.campo = max;
        }
    }

    /// Buffer de texto do campo selecionado (só para campos 1 em diante).
    fn buffer_atual(&mut self) -> &mut String {
        match (self.campo, self.modo) {
            (1, _) => &mut self.buf_porta,
            (2, Modo::Receptor) => &mut self.buf_saida,
            (2, Modo::EmissorTeste) => &mut self.buf_endereco,
            (3, Modo::Receptor) => &mut self.buf_filtro,
            (3, Modo::EmissorTeste) => &mut self.buf_intervalo,
            _ => &mut self.buf_frases,
        }
    }

    pub fn ip_selecionado(&self) -> Option<String> {
        self.grupos.keys().nth(self.ip_sel).cloned()
    }

    /// Mensagens (payloads distintos) do IP selecionado.
    pub fn mensagens_do_ip_selecionado(&self) -> Option<&[FraseAgrupada]> {
        self.grupos.values().nth(self.ip_sel).map(Vec::as_slice)
    }

    /// Mensagem selecionada no modo avançado.
    pub fn mensagem_selecionada(&self) -> Option<&FraseAgrupada> {
        self.mensagens_do_ip_selecionado()?.get(self.msg_sel)
    }

    fn linhas_do_ip_selecionado(&self) -> u16 {
        self.ip_selecionado()
            .and_then(|ip| self.grupos.get(&ip))
            .map(|v| v.len() as u16)
            .unwrap_or(0)
    }

    fn voltar_para_config(&mut self) {
        self.parar_tudo();
        self.tela = Tela::Config;
        self.status = String::from("Parado. Ajuste e Enter para recomeçar.");
    }

    fn iniciar_captura(&mut self) {
        let porta: u16 = match self.buf_porta.trim().parse() {
            Ok(p) if p > 0 => p,
            _ => {
                self.status = String::from("Porta inválida (use um número de 1 a 65535).");
                return;
            }
        };
        let mut saida = PathBuf::from(self.buf_saida.trim());
        if saida.as_os_str().is_empty() {
            self.status = String::from("Informe um nome de arquivo de saída.");
            return;
        }
        // Só deixa mudar o NOME: a extensão é sempre .csv (corrige o que o
        // usuário digitar, ex.: "dados.txt" -> "dados.csv").
        saida.set_extension("csv");
        self.buf_saida = saida.to_string_lossy().into_owned();
        let config = Config {
            porta,
            saida: saida.clone(),
            filtro_ip: self.config_filtro(),
            offset_horas: self.offset_horas,
        };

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

        let stem = saida
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| String::from("saida"));
        let caminho_ident = saida.with_file_name(format!("{stem}_identificacoes.csv"));
        let caminho_dossie = saida.with_file_name(format!("{stem}_dossie.pdf"));

        let abs = std::path::absolute(&saida).unwrap_or_else(|_| saida.clone());
        let abs_ident =
            std::path::absolute(&caminho_ident).unwrap_or_else(|_| caminho_ident.clone());
        self.info_salvamento = format!(
            "Salvando em: {}   |   Identificações: {}",
            abs.display(),
            abs_ident.display()
        );

        let (tx, rx) = mpsc::channel();
        let parar = Arc::new(AtomicBool::new(false));
        let parar_thread = parar.clone();
        let handle = thread::spawn(move || {
            let _ = escutar(socket, config, tx, parar_thread);
        });

        self.rx = Some(rx);
        self.parar = Some(parar);
        self.handle = Some(handle);
        self.csv = Some(csv);
        self.caminho_ident = Some(caminho_ident);
        self.caminho_dossie = Some(caminho_dossie);
        self.grupos.clear();
        self.posicoes.clear();
        self.identificacoes.clear();
        self.total = 0;
        self.ip_sel = 0;
        self.msg_sel = 0;
        self.scroll = 0;
        self.scroll_detalhe = 0;
        self.historico = Historico::default();
        self.porta_captura = porta;
        self.filtro_captura = self.config_filtro();
        self.nome_csv = saida
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.inicio_captura = horario_iso(self.offset_horas);
        self.inicio_instante = Instant::now();
        self.status = String::from("Capturando... selecione um grupo e Enter para identificar.");
        self.tela = Tela::Capturando;
    }

    /// Filtro de IP digitado na configuração (`None` = todos).
    fn config_filtro(&self) -> Option<String> {
        let f = self.buf_filtro.trim();
        (!f.is_empty()).then(|| f.to_string())
    }

    fn iniciar_emissor(&mut self) {
        let porta: u16 = match self.buf_porta.trim().parse() {
            Ok(p) if p > 0 => p,
            _ => {
                self.status = String::from("Porta inválida (use um número de 1 a 65535).");
                return;
            }
        };
        let endereco = self.buf_endereco.trim().to_string();
        if endereco.is_empty() {
            self.status = String::from("Informe o endereço de destino (ex.: 255.255.255.255).");
            return;
        }
        let intervalo: u64 = match self.buf_intervalo.trim().parse() {
            Ok(n) if n > 0 => n,
            _ => {
                self.status = String::from("Intervalo inválido (segundos, mínimo 1).");
                return;
            }
        };

        let socket = match emissor::criar_socket() {
            Ok(s) => s,
            Err(e) => {
                self.status = format!("{e}");
                return;
            }
        };
        let destino = format!("{endereco}:{porta}");

        // Frases: as que a pessoa digitou (separadas por ;) ou o conjunto padrão.
        let frases: Vec<String> = {
            let custom: Vec<String> = self
                .buf_frases
                .split(';')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            if custom.is_empty() {
                emissor::FRASES.iter().map(|s| s.to_string()).collect()
            } else {
                custom
            }
        };

        let (tx, rx) = mpsc::channel();
        let parar = Arc::new(AtomicBool::new(false));
        let parar_thread = parar.clone();
        let destino_thread = destino.clone();
        let handle = thread::spawn(move || {
            emissor::transmitir(
                socket,
                destino_thread,
                Duration::from_secs(intervalo),
                frases,
                tx,
                parar_thread,
            );
        });

        self.rx_emissor = Some(rx);
        self.parar = Some(parar);
        self.handle = Some(handle);
        self.enviadas.clear();
        self.total_enviadas = 0;
        self.destino_emissor = destino.clone();
        self.status = format!("Enviando para {destino} a cada {intervalo}s.  Esc: voltar");
        self.tela = Tela::Emitindo;
    }

    /// Para qualquer thread (captura ou emissão) e libera os recursos.
    pub fn parar_tudo(&mut self) {
        if let Some(p) = &self.parar {
            p.store(true, Ordering::Relaxed);
        }
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        self.rx = None;
        self.rx_emissor = None;
        self.parar = None;
        self.csv = None;
    }

    /// Atualiza a leitura de CPU/memória, no máximo uma vez por segundo.
    pub fn tick_recursos(&mut self) {
        if self.ultimo_recursos.elapsed() >= Duration::from_secs(1) {
            self.uso = self.monitor.atualizar();
            self.historico.fechar_segundo(&self.uso);
            self.ultimo_recursos = Instant::now();
        }
    }

    /// Soma a mensagem à linha do mesmo payload no grupo do IP, ou cria uma nova.
    ///
    /// A busca é pelo índice `posicoes` (HashMap), em tempo constante: com uma
    /// busca linear, cada mensagem nova era comparada com todas as frases do
    /// grupo, e uma inundação de frases diferentes ficava cada vez mais lenta.
    fn agrupar(&mut self, m: Mensagem) {
        let lista = self.grupos.entry(m.ip_origem.clone()).or_default();
        let posicoes = self.posicoes.entry(m.ip_origem).or_default();
        if let Some(&pos) = posicoes.get(m.payload.as_slice()) {
            let linha = &mut lista[pos];
            linha.vezes += 1;
            linha.origem = m.origem;
            if linha.horarios.len() == HORARIOS_GUARDADOS {
                linha.horarios.pop_front();
            }
            linha.horarios.push_back(m.horario.clone());
            linha.ultimo = m.horario;
        } else {
            let payload: Rc<[u8]> = m.payload.into();
            posicoes.insert(Rc::clone(&payload), lista.len());
            lista.push(FraseAgrupada {
                payload,
                texto: m.texto,
                tipo: m.tipo,
                alertas: m.alertas,
                vezes: 1,
                primeiro: m.horario.clone(),
                ultimo: m.horario.clone(),
                origem: m.origem,
                horarios: VecDeque::from([m.horario]),
            });
        }
    }

    /// Pega o que chegou pelos canais (mensagens recebidas ou frases enviadas).
    pub fn drenar(&mut self) {
        if let Some(rx) = &self.rx {
            let novas: Vec<Mensagem> = rx.try_iter().collect();
            for m in novas {
                self.total += 1;
                if let Some(csv) = &mut self.csv {
                    if let Err(e) = csv.gravar(&m) {
                        self.status = format!(
                            "ERRO ao gravar o CSV (mensagens podem faltar no arquivo): {e}"
                        );
                    }
                }
                self.historico.contar(m.payload.len());
                self.agrupar(m);
            }
            let ultimo = self.grupos.len().saturating_sub(1);
            if self.ip_sel > ultimo {
                self.ip_sel = ultimo;
            }
        }

        if let Some(rx) = &self.rx_emissor {
            let novas: Vec<String> = rx.try_iter().collect();
            for frase in novas {
                self.total_enviadas += 1;
                self.enviadas.push(frase);
            }
            // Mantém só as últimas 100 na tela.
            let excesso = self.enviadas.len().saturating_sub(100);
            if excesso > 0 {
                self.enviadas.drain(0..excesso);
            }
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
pub(crate) mod testes {
    use super::*;

    fn app_com_grupo() -> App {
        let mut a = App::new();
        a.tela = Tela::Capturando;
        a.grupos.insert(
            "192.168.0.9".to_string(),
            vec![FraseAgrupada {
                payload: Rc::from(&b"oi"[..]),
                texto: "oi".to_string(),
                tipo: Tipo::Frase,
                alertas: Vec::new(),
                vezes: 1,
                primeiro: "x".to_string(),
                ultimo: "x".to_string(),
                origem: "192.168.0.9:5000".to_string(),
                horarios: VecDeque::from(["x".to_string()]),
            }],
        );
        a
    }

    fn mensagem(ip: &str, payload: &[u8]) -> Mensagem {
        let i = receptor_core::mensagem::interpretar(payload);
        Mensagem {
            ip_origem: ip.to_string(),
            origem: format!("{ip}:5000"),
            payload: payload.to_vec(),
            texto: i.texto,
            tipo: i.tipo,
            alertas: i.alertas,
            horario: "x".to_string(),
        }
    }

    /// Um IP com duas mensagens: "oi" e "oi " (esta com alerta de espaço).
    pub(crate) fn app_com_mensagens() -> App {
        let mut a = App::new();
        a.agrupar(mensagem("10.0.0.1", b"oi"));
        a.agrupar(mensagem("10.0.0.1", b"oi "));
        a.agrupar(mensagem("10.0.0.2", b"outro ip"));
        a
    }

    #[test]
    fn tab_percorre_as_tres_colunas_nos_dois_sentidos() {
        let mut a = app_com_mensagens();
        a.tela = Tela::Capturando;
        a.avancado = true;
        for esperado in [Foco::Mensagens, Foco::Detalhe, Foco::Ips] {
            a.on_key(KeyCode::Tab);
            assert_eq!(a.foco, esperado);
        }
        a.on_key(KeyCode::BackTab);
        assert_eq!(a.foco, Foco::Detalhe);
    }

    #[test]
    fn navegacao_respeita_os_limites_e_trocar_de_ip_volta_para_a_primeira_mensagem() {
        let mut a = app_com_mensagens();
        a.tela = Tela::Capturando;
        a.avancado = true;
        a.foco = Foco::Mensagens;
        for _ in 0..5 {
            a.on_key(KeyCode::Down);
        }
        assert_eq!(a.msg_sel, 1, "não passa da última mensagem");
        assert_eq!(
            a.mensagem_selecionada().map(|m| &*m.payload),
            Some(&b"oi "[..])
        );

        a.foco = Foco::Ips;
        a.on_key(KeyCode::Down);
        assert_eq!(a.ip_selecionado().as_deref(), Some("10.0.0.2"));
        assert_eq!(a.msg_sel, 0);
    }

    #[test]
    fn guarda_origem_e_horarios_de_cada_chegada() {
        let mut a = App::new();
        for horario in ["h1", "h2", "h3"] {
            let mut m = mensagem("10.0.0.1", b"oi");
            m.horario = horario.to_string();
            a.agrupar(m);
        }
        let linha = &a.grupos["10.0.0.1"][0];
        assert_eq!(linha.vezes, 3);
        assert_eq!(
            (linha.primeiro.as_str(), linha.ultimo.as_str()),
            ("h1", "h3")
        );
        assert_eq!(linha.horarios, ["h1", "h2", "h3"]);
        assert_eq!(linha.origem, "10.0.0.1:5000");
    }

    #[test]
    fn v_alterna_o_modo_avancado_sem_perder_a_selecao() {
        let mut a = app_com_mensagens();
        a.tela = Tela::Capturando;
        a.ip_sel = 1;
        a.on_key(KeyCode::Char('v'));
        assert!(a.avancado);
        assert_eq!(a.ip_sel, 1);
        a.on_key(KeyCode::Char('v'));
        assert!(!a.avancado);
    }

    #[test]
    fn agrupa_pelo_payload_exato() {
        let mut a = App::new();
        for payload in [
            &b"oi"[..],
            b"oi",
            b"oi ",
            br#"{"frase":"oi","a":1}"#,
            br#"{"frase":"oi","b":2}"#,
        ] {
            a.agrupar(mensagem("10.0.0.1", payload));
        }
        a.agrupar(mensagem("10.0.0.2", b"oi"));

        let linhas = &a.grupos["10.0.0.1"];
        assert_eq!(linhas.len(), 4, "payloads diferentes devem ficar separados");
        assert_eq!(linhas[0].vezes, 2);
        assert!(linhas[1..].iter().all(|l| l.vezes == 1));
        assert_eq!(a.grupos["10.0.0.2"][0].vezes, 1, "cada IP tem seu grupo");
    }

    #[test]
    fn agrupar_inundacao_de_frases_diferentes_e_rapido() {
        let mut a = App::new();
        let inicio = Instant::now();
        for i in 0..20_000 {
            a.agrupar(mensagem("10.0.0.1", format!("D6 flood {i}").as_bytes()));
        }
        a.agrupar(mensagem("10.0.0.1", b"D6 flood 7"));
        let tempo = inicio.elapsed();

        assert_eq!(a.grupos["10.0.0.1"].len(), 20_000);
        assert_eq!(a.grupos["10.0.0.1"][7].vezes, 2);
        assert!(tempo < Duration::from_secs(2), "agrupar levou {tempo:?}");
    }

    #[test]
    fn identifica_o_grupo_selecionado() {
        let mut a = app_com_grupo();
        assert!(!a.on_key(KeyCode::Enter));
        assert!(a.editando_nome.is_some());
        for c in "Banco Master".chars() {
            a.on_key(KeyCode::Char(c));
        }
        a.on_key(KeyCode::Enter);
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
    fn seta_alterna_o_modo_na_config() {
        let mut a = App::new();
        assert_eq!(a.modo, Modo::Receptor); // padrão: atividade
        assert_eq!(a.campo, 0); // começa no campo "Modo"
        a.on_key(KeyCode::Right);
        assert_eq!(a.modo, Modo::EmissorTeste);
        a.on_key(KeyCode::Char(' '));
        assert_eq!(a.modo, Modo::Receptor);
    }
}
