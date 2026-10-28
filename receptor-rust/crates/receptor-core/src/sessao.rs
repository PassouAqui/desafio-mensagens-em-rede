//! Estado de uma captura, independente de interface: agrupa as mensagens por
//! IP e por payload exato, guarda o hostname e a taxa de cada IP, os nomes de
//! grupo dados aos IPs e as sugestões de IPs que parecem ser do mesmo grupo.
//! A TUI e a GUI usam a mesma sessão.
//!
//! Um **grupo** é o conjunto de IPs com o mesmo nome: um grupo pode mandar de
//! várias máquinas (IPs e hostnames diferentes). Quem junta é você, ao nomear;
//! o receptor só sugere ([`Sugestao`]).

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::dossie::{Dossie, FraseDossie, GrupoDossie};
use crate::hostname::Hostname;
use crate::mensagem::{rotulos, Alerta, Mensagem, Tipo};
use crate::similaridade;

/// Quantos horários de chegada cada payload guarda.
pub const HORARIOS_GUARDADOS: usize = 50;
/// Janela da taxa de mensagens por IP.
const MINUTO: Duration = Duration::from_secs(60);
/// Chegadas guardadas por IP para a taxa (protege contra inundação).
const MAX_CHEGADAS: usize = 5_000;

/// Um payload distinto recebido de um IP, com contagem e horários.
///
/// O agrupamento é pelo payload exato, não pelo texto: dois datagramas que só
/// diferem num campo extra do JSON ou num espaço no fim ficam em linhas
/// separadas. O payload é compartilhado (`Arc`) com o índice da sessão.
#[derive(Clone, Debug)]
pub struct MensagemAgrupada {
    pub payload: Arc<[u8]>,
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

/// Onde uma mensagem foi parar: o IP e a posição dela no grupo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Posicao {
    pub ip: String,
    pub indice: usize,
    /// `true` se o payload é novo (linha nova), `false` se só somou à contagem.
    pub nova: bool,
}

/// Uma frase de um IP parecida com uma frase do outro.
#[derive(Clone, Debug, PartialEq)]
pub struct FrasesParecidas {
    pub texto_a: String,
    pub texto_b: String,
    /// De [`similaridade::LIMIAR`] a 1 (1 = mesmas palavras).
    pub similaridade: f32,
}

/// Dois IPs que parecem ser do mesmo grupo, e por quê.
#[derive(Clone, Debug, PartialEq)]
pub struct Sugestao {
    /// Os dois IPs (`a < b`).
    pub a: String,
    pub b: String,
    /// Os dois responderam com o mesmo hostname.
    pub mesmo_hostname: Option<String>,
    /// Frases parecidas (da mais parecida para a menos).
    pub frases: Vec<FrasesParecidas>,
}

impl Sugestao {
    /// O IP do par que não é `ip`.
    pub fn outro(&self, ip: &str) -> &str {
        if self.a == ip {
            &self.b
        } else {
            &self.a
        }
    }

    /// Resumo do motivo, ex.: "3 frases parecidas · mesmo hostname LAB-PC07".
    pub fn motivo(&self) -> String {
        let mut partes = Vec::new();
        match self.frases.len() {
            0 => {}
            1 => partes.push("1 frase parecida".to_string()),
            n => partes.push(format!("{n} frases parecidas")),
        }
        if let Some(h) = &self.mesmo_hostname {
            partes.push(format!("mesmo hostname {h}"));
        }
        partes.join(" · ")
    }

    /// Força da sugestão: cada frase conta 1; o mesmo hostname, 3.
    fn peso(&self) -> usize {
        self.frases.len() + if self.mesmo_hostname.is_some() { 3 } else { 0 }
    }

    /// As frases vistas do lado de `ip` (texto de `ip`, texto do outro).
    pub fn frases_de(&self, ip: &str) -> Vec<(&str, &str, f32)> {
        self.frases
            .iter()
            .map(|f| {
                if self.a == ip {
                    (f.texto_a.as_str(), f.texto_b.as_str(), f.similaridade)
                } else {
                    (f.texto_b.as_str(), f.texto_a.as_str(), f.similaridade)
                }
            })
            .collect()
    }
}

/// Resultado de [`Sessao::juntar`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Juntar {
    /// Um dos dois já tinha nome; o outro recebeu o mesmo.
    Feito { nome: String, ip_nomeado: String },
    /// Nenhum dos dois tem nome: é preciso escolher um (ver [`Sessao::nomear_varios`]).
    SemNome,
    /// Os dois já têm nomes diferentes: nada foi mudado.
    Conflito { nome_a: String, nome_b: String },
}

#[derive(Default)]
pub struct Sessao {
    /// Mensagens por IP, na ordem em que cada payload apareceu pela primeira vez.
    pub por_ip: BTreeMap<String, Vec<MensagemAgrupada>>,
    /// Índice por IP: payload exato -> posição em `por_ip`. Busca em tempo
    /// constante: com busca linear, uma inundação de frases diferentes ficava
    /// cada vez mais lenta.
    posicoes: HashMap<String, HashMap<Arc<[u8]>, usize>>,
    /// Nome de grupo dado a cada IP. IPs com o mesmo nome são um grupo só.
    pub identificacoes: BTreeMap<String, String>,
    /// Nome da máquina de cada IP, quando ela respondeu (ver [`crate::hostname`]).
    pub hostnames: BTreeMap<String, Hostname>,
    /// Chegadas do último minuto por IP, para a taxa.
    chegadas: HashMap<String, VecDeque<Instant>>,
    /// Pares de IPs parecidos (sem olhar os nomes; o filtro é na leitura).
    sugestoes: Vec<Sugestao>,
    /// Chegou frase nova ou hostname desde o último cálculo das sugestões.
    sugestoes_velhas: bool,
    /// Total de datagramas recebidos (com repetições).
    pub total: u64,
}

impl Sessao {
    /// Soma a mensagem à linha do mesmo payload no grupo do IP, ou cria uma nova.
    pub fn agrupar(&mut self, m: Mensagem) -> Posicao {
        self.total += 1;
        let ip = m.ip_origem.clone();
        self.contar_chegada(&ip, Instant::now());
        let lista = self.por_ip.entry(ip.clone()).or_default();
        let posicoes = self.posicoes.entry(m.ip_origem).or_default();
        if let Some(&indice) = posicoes.get(m.payload.as_slice()) {
            let linha = &mut lista[indice];
            linha.vezes += 1;
            linha.origem = m.origem;
            if linha.horarios.len() == HORARIOS_GUARDADOS {
                linha.horarios.pop_front();
            }
            linha.horarios.push_back(m.horario.clone());
            linha.ultimo = m.horario;
            return Posicao {
                ip,
                indice,
                nova: false,
            };
        }
        let payload: Arc<[u8]> = m.payload.into();
        let indice = lista.len();
        posicoes.insert(Arc::clone(&payload), indice);
        lista.push(MensagemAgrupada {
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
        self.sugestoes_velhas = true;
        Posicao {
            ip,
            indice,
            nova: true,
        }
    }

    fn contar_chegada(&mut self, ip: &str, agora: Instant) {
        let fila = self.chegadas.entry(ip.to_string()).or_default();
        while fila
            .front()
            .is_some_and(|&t| agora.duration_since(t) > MINUTO)
        {
            fila.pop_front();
        }
        if fila.len() == MAX_CHEGADAS {
            fila.pop_front();
        }
        fila.push_back(agora);
    }

    /// Mensagens que o IP mandou no último minuto.
    pub fn por_minuto(&self, ip: &str) -> usize {
        let agora = Instant::now();
        self.chegadas.get(ip).map_or(0, |fila| {
            fila.iter()
                .rev()
                .take_while(|&&t| agora.duration_since(t) <= MINUTO)
                .count()
        })
    }

    /// Mensagens de um IP (vazio se o IP não mandou nada).
    pub fn mensagens(&self, ip: &str) -> &[MensagemAgrupada] {
        self.por_ip.get(ip).map_or(&[], Vec::as_slice)
    }

    /// Guarda o hostname descoberto para o IP.
    pub fn definir_hostname(&mut self, ip: &str, hostname: Option<Hostname>) {
        if let Some(h) = hostname {
            self.hostnames.insert(ip.to_string(), h);
            self.sugestoes_velhas = true;
        }
    }

    /// Hostname do IP, se conhecido.
    pub fn hostname(&self, ip: &str) -> Option<&str> {
        self.hostnames.get(ip).map(|h| h.nome.as_str())
    }

    /// Dá um nome de grupo ao IP; um nome vazio (ou só espaços) remove a
    /// identificação. Se já existe um grupo com o mesmo nome escrito de outro
    /// jeito ("banco master" e "Banco Master"), usa a grafia que já existe.
    /// Devolve o nome gravado, se houver.
    pub fn nomear(&mut self, ip: &str, nome: &str) -> Option<String> {
        let nome = nome.trim();
        if nome.is_empty() {
            self.identificacoes.remove(ip);
            return None;
        }
        let chave = chave_nome(nome);
        let nome = self
            .identificacoes
            .values()
            .find(|n| chave_nome(n) == chave)
            .cloned()
            .unwrap_or_else(|| nome.to_string());
        self.identificacoes.insert(ip.to_string(), nome.clone());
        Some(nome)
    }

    /// Dá o mesmo nome de grupo a vários IPs (ver [`Sessao::nomear`]).
    pub fn nomear_varios(&mut self, ips: &[&str], nome: &str) -> Option<String> {
        let mut gravado = None;
        for ip in ips {
            gravado = self.nomear(ip, nome);
        }
        gravado
    }

    /// Põe `ip` e `outro` no mesmo grupo, se um deles já tem nome.
    pub fn juntar(&mut self, ip: &str, outro: &str) -> Juntar {
        let nome_ip = self.identificacoes.get(ip).cloned();
        let nome_outro = self.identificacoes.get(outro).cloned();
        match (nome_ip, nome_outro) {
            (None, None) => Juntar::SemNome,
            (Some(a), Some(b)) if a != b => Juntar::Conflito {
                nome_a: a,
                nome_b: b,
            },
            (Some(nome), _) => {
                self.nomear(outro, &nome);
                Juntar::Feito {
                    nome,
                    ip_nomeado: outro.to_string(),
                }
            }
            (None, Some(nome)) => {
                self.nomear(ip, &nome);
                Juntar::Feito {
                    nome,
                    ip_nomeado: ip.to_string(),
                }
            }
        }
    }

    /// Nome do grupo do IP, se identificado.
    pub fn grupo(&self, ip: &str) -> Option<&str> {
        self.identificacoes.get(ip).map(String::as_str)
    }

    /// Grupos identificados: nome -> IPs.
    pub fn grupos(&self) -> BTreeMap<&str, Vec<&str>> {
        let mut grupos: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (ip, nome) in &self.identificacoes {
            grupos.entry(nome).or_default().push(ip);
        }
        grupos
    }

    /// Quantas mensagens distintas têm pelo menos um alerta.
    pub fn com_alerta(&self) -> usize {
        self.por_ip
            .values()
            .flatten()
            .filter(|m| !m.alertas.is_empty())
            .count()
    }

    /// `true` se chegou frase nova ou hostname desde o último cálculo.
    pub fn sugestoes_desatualizadas(&self) -> bool {
        self.sugestoes_velhas
    }

    /// Recalcula as sugestões, se algo mudou. Compara as frases de todos os
    /// IPs entre si (ver [`similaridade`]): chame no máximo uma vez por
    /// segundo, não a cada mensagem.
    pub fn atualizar_sugestoes(&mut self) {
        if !self.sugestoes_velhas {
            return;
        }
        self.sugestoes_velhas = false;

        let ips: Vec<&String> = self.por_ip.keys().collect();
        // As mais repetidas primeiro: o conjunto do grupo se repete; uma
        // inundação de frases únicas fica de fora do limite.
        let conjuntos: Vec<Vec<&str>> = self
            .por_ip
            .values()
            .map(|msgs| {
                let mut ordem: Vec<&MensagemAgrupada> = msgs.iter().collect();
                ordem.sort_by_key(|m| std::cmp::Reverse(m.vezes));
                ordem.into_iter().map(|m| m.texto.as_str()).collect()
            })
            .collect();

        let mut pares: BTreeMap<(String, String), Sugestao> = BTreeMap::new();
        for s in similaridade::comparar(&conjuntos) {
            let (a, b) = (ips[s.a].clone(), ips[s.b].clone());
            let frases = s
                .pares
                .iter()
                .map(|p| FrasesParecidas {
                    texto_a: conjuntos[s.a][p.frase_a].to_string(),
                    texto_b: conjuntos[s.b][p.frase_b].to_string(),
                    similaridade: p.similaridade,
                })
                .collect();
            pares.insert(
                (a.clone(), b.clone()),
                Sugestao {
                    a,
                    b,
                    mesmo_hostname: None,
                    frases,
                },
            );
        }

        // Mesmo hostname em IPs diferentes: a mesma máquina trocou de IP (ou
        // tem duas placas de rede).
        let hosts: Vec<(&String, String)> = self
            .hostnames
            .iter()
            .filter(|(ip, _)| self.por_ip.contains_key(*ip))
            .map(|(ip, h)| (ip, h.nome.to_lowercase()))
            .collect();
        for (i, (a, ha)) in hosts.iter().enumerate() {
            for (b, hb) in &hosts[i + 1..] {
                if ha == hb {
                    pares
                        .entry(((*a).clone(), (*b).clone()))
                        .or_insert_with(|| Sugestao {
                            a: (*a).clone(),
                            b: (*b).clone(),
                            mesmo_hostname: None,
                            frases: Vec::new(),
                        })
                        .mesmo_hostname = Some(self.hostnames[*a].nome.clone());
                }
            }
        }

        let mut lista: Vec<Sugestao> = pares.into_values().collect();
        lista.sort_by_key(|s| std::cmp::Reverse(s.peso()));
        self.sugestoes = lista;
    }

    /// Sugestões ainda abertas (os dois IPs não estão no mesmo grupo), das
    /// mais fortes para as mais fracas. Ver [`Sessao::atualizar_sugestoes`].
    pub fn sugestoes(&self) -> impl Iterator<Item = &Sugestao> {
        self.sugestoes.iter().filter(|s| {
            let (ga, gb) = (self.grupo(&s.a), self.grupo(&s.b));
            ga.is_none() || ga != gb
        })
    }

    /// Sugestões abertas que envolvem o IP.
    pub fn sugestoes_de<'a>(&'a self, ip: &'a str) -> impl Iterator<Item = &'a Sugestao> {
        self.sugestoes().filter(move |s| s.a == ip || s.b == ip)
    }

    /// IP com o hostname, ex.: "10.0.0.5 (LAB-PC07)".
    pub fn rotulo_ip(&self, ip: &str) -> String {
        match self.hostname(ip) {
            Some(h) => format!("{ip} ({h})"),
            None => ip.to_string(),
        }
    }

    /// Dossiê com o estado atual da captura: uma seção por grupo identificado
    /// (com todos os IPs dele e as frases somadas) e uma por IP sem nome.
    pub fn dossie(&mut self, inicio: String, gerado_em: String) -> Dossie {
        self.atualizar_sugestoes();
        let frase = |m: &MensagemAgrupada| FraseDossie {
            texto: m.texto.clone(),
            vezes: m.vezes,
            ultimo: m.ultimo.clone(),
            bruto: m.tipo == Tipo::Bruto,
            alertas: rotulos(&m.alertas),
        };

        let mut grupos = Vec::new();
        for (nome, ips) in self.grupos() {
            // A mesma frase vinda de IPs diferentes vira uma linha só.
            let mut frases: Vec<FraseDossie> = Vec::new();
            let mut posicao: HashMap<String, usize> = HashMap::new();
            for ip in &ips {
                for m in self.mensagens(ip) {
                    match posicao.get(&m.texto) {
                        Some(&i) => {
                            frases[i].vezes += m.vezes;
                            if m.ultimo > frases[i].ultimo {
                                frases[i].ultimo = m.ultimo.clone();
                            }
                        }
                        None => {
                            posicao.insert(m.texto.clone(), frases.len());
                            frases.push(frase(m));
                        }
                    }
                }
            }
            grupos.push(GrupoDossie {
                nome: Some(nome.to_string()),
                ips: ips.iter().map(|ip| self.rotulo_ip(ip)).collect(),
                frases,
            });
        }
        for (ip, mensagens) in &self.por_ip {
            if !self.identificacoes.contains_key(ip) {
                grupos.push(GrupoDossie {
                    nome: None,
                    ips: vec![self.rotulo_ip(ip)],
                    frases: mensagens.iter().map(frase).collect(),
                });
            }
        }

        let sugestoes = self
            .sugestoes()
            .map(|s| {
                let nome = |ip: &str| {
                    self.grupo(ip)
                        .map_or_else(String::new, |n| format!(" [{n}]"))
                };
                format!(
                    "{}{} e {}{}: {}",
                    self.rotulo_ip(&s.a),
                    nome(&s.a),
                    self.rotulo_ip(&s.b),
                    nome(&s.b),
                    s.motivo()
                )
            })
            .collect();

        Dossie {
            inicio,
            gerado_em,
            total_mensagens: self.total,
            total_ips: self.por_ip.len(),
            grupos,
            sugestoes,
        }
    }
}

/// Nome de grupo comparável: sem caixa, acento e pontuação.
fn chave_nome(nome: &str) -> String {
    let palavras = similaridade::palavras(nome);
    if palavras.is_empty() {
        nome.trim().to_lowercase()
    } else {
        palavras.join(" ")
    }
}

#[cfg(test)]
mod testes {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::hostname::Fonte;
    use crate::mensagem::interpretar;

    fn mensagem(ip: &str, payload: &[u8]) -> Mensagem {
        let i = interpretar(payload);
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

    fn host(nome: &str) -> Option<Hostname> {
        Some(Hostname {
            nome: nome.to_string(),
            fonte: Fonte::NetBios,
        })
    }

    #[test]
    fn agrupa_pelo_payload_exato() {
        let mut s = Sessao::default();
        for payload in [
            &b"oi"[..],
            b"oi",
            b"oi ",
            br#"{"frase":"oi","a":1}"#,
            br#"{"frase":"oi","b":2}"#,
        ] {
            s.agrupar(mensagem("10.0.0.1", payload));
        }
        s.agrupar(mensagem("10.0.0.2", b"oi"));

        let linhas = s.mensagens("10.0.0.1");
        assert_eq!(linhas.len(), 4, "payloads diferentes devem ficar separados");
        assert_eq!(linhas[0].vezes, 2);
        assert!(linhas[1..].iter().all(|l| l.vezes == 1));
        assert_eq!(s.mensagens("10.0.0.2")[0].vezes, 1, "cada IP tem seu grupo");
        assert_eq!(s.total, 6);
    }

    #[test]
    fn agrupar_informa_a_posicao_e_se_e_nova() {
        let mut s = Sessao::default();
        let p = s.agrupar(mensagem("10.0.0.1", b"a"));
        assert_eq!((p.indice, p.nova), (0, true));
        s.agrupar(mensagem("10.0.0.1", b"b"));
        let p = s.agrupar(mensagem("10.0.0.1", b"a"));
        assert_eq!((p.ip.as_str(), p.indice, p.nova), ("10.0.0.1", 0, false));
    }

    #[test]
    fn agrupar_inundacao_de_frases_diferentes_e_rapido() {
        let mut s = Sessao::default();
        let inicio = Instant::now();
        for i in 0..20_000 {
            s.agrupar(mensagem("10.0.0.1", format!("D6 flood {i}").as_bytes()));
        }
        s.agrupar(mensagem("10.0.0.1", b"D6 flood 7"));
        s.agrupar(mensagem("10.0.0.2", b"D6 flood 7"));
        s.atualizar_sugestoes();
        let tempo = inicio.elapsed();

        assert_eq!(s.mensagens("10.0.0.1").len(), 20_000);
        assert_eq!(s.mensagens("10.0.0.1")[7].vezes, 2);
        assert!(tempo < Duration::from_secs(3), "agrupar levou {tempo:?}");
    }

    #[test]
    fn guarda_origem_e_horarios_de_cada_chegada() {
        let mut s = Sessao::default();
        for horario in ["h1", "h2", "h3"] {
            let mut m = mensagem("10.0.0.1", b"oi");
            m.horario = horario.to_string();
            s.agrupar(m);
        }
        let linha = &s.mensagens("10.0.0.1")[0];
        assert_eq!(linha.vezes, 3);
        assert_eq!(
            (linha.primeiro.as_str(), linha.ultimo.as_str()),
            ("h1", "h3")
        );
        assert_eq!(linha.horarios, ["h1", "h2", "h3"]);
        assert_eq!(linha.origem, "10.0.0.1:5000");
    }

    #[test]
    fn conta_as_mensagens_do_ultimo_minuto_por_ip() {
        let mut s = Sessao::default();
        for i in 0..19 {
            s.agrupar(mensagem("10.0.0.1", format!("frase {i}").as_bytes()));
        }
        s.agrupar(mensagem("10.0.0.2", b"uma"));
        assert_eq!(s.por_minuto("10.0.0.1"), 19);
        assert_eq!(s.por_minuto("10.0.0.2"), 1);
        assert_eq!(s.por_minuto("10.0.0.3"), 0);
    }

    #[test]
    fn nomear_e_remover_com_nome_vazio() {
        let mut s = Sessao::default();
        assert_eq!(s.nomear("10.0.0.1", "  Banco  "), Some("Banco".into()));
        assert_eq!(s.identificacoes["10.0.0.1"], "Banco");
        assert_eq!(s.nomear("10.0.0.1", "   "), None);
        assert!(s.identificacoes.is_empty());
    }

    #[test]
    fn mesmo_nome_escrito_diferente_vira_o_mesmo_grupo() {
        let mut s = Sessao::default();
        s.nomear("10.0.0.1", "Banco Master");
        assert_eq!(
            s.nomear("10.0.0.7", "banco  MASTER"),
            Some("Banco Master".into())
        );
        assert_eq!(
            s.nomear("10.0.0.9", "Ótica Visão"),
            Some("Ótica Visão".into())
        );
        assert_eq!(
            s.nomear("10.0.0.3", "otica visao"),
            Some("Ótica Visão".into())
        );
        let grupos = s.grupos();
        assert_eq!(grupos["Banco Master"], ["10.0.0.1", "10.0.0.7"]);
        assert_eq!(grupos["Ótica Visão"], ["10.0.0.3", "10.0.0.9"]);
    }

    /// Dois IPs do mesmo grupo (frases com outra caixa e sem acento) e um de
    /// outro grupo.
    fn sessao_com_dois_grupos() -> Sessao {
        let mut s = Sessao::default();
        for frase in [
            "Aqui, cada centavo seu rende mais do que você imagina",
            "Quem é mestre das próprias finanças dorme tranquilo",
            "Bom dia a todos, que a semana seja produtiva",
        ] {
            s.agrupar(mensagem("10.0.0.1", frase.as_bytes()));
        }
        for frase in [
            "quem e mestre das proprias financas dorme tranquilo",
            "AQUI CADA CENTAVO SEU RENDE MAIS DO QUE VOCE IMAGINA",
        ] {
            s.agrupar(mensagem("10.0.0.2", frase.as_bytes()));
        }
        for frase in [
            "Seu pet merece o melhor banho da cidade",
            "Bom dia a todos, hoje tem prova de redes",
        ] {
            s.agrupar(mensagem("10.0.0.3", frase.as_bytes()));
        }
        s
    }

    #[test]
    fn sugere_ips_com_frases_parecidas() {
        let mut s = sessao_com_dois_grupos();
        assert!(s.sugestoes_desatualizadas());
        s.atualizar_sugestoes();
        assert!(!s.sugestoes_desatualizadas());
        let lista: Vec<&Sugestao> = s.sugestoes().collect();
        assert_eq!(lista.len(), 1, "{lista:?}");
        assert_eq!(
            (lista[0].a.as_str(), lista[0].b.as_str()),
            ("10.0.0.1", "10.0.0.2")
        );
        assert_eq!(lista[0].frases.len(), 2);
        assert_eq!(lista[0].motivo(), "2 frases parecidas");
        assert_eq!(lista[0].outro("10.0.0.2"), "10.0.0.1");
        assert_eq!(s.sugestoes_de("10.0.0.3").count(), 0);
    }

    #[test]
    fn mesmo_hostname_tambem_sugere() {
        let mut s = sessao_com_dois_grupos();
        s.definir_hostname("10.0.0.3", host("LAB-PC07"));
        s.definir_hostname("10.0.0.1", host("lab-pc07"));
        s.atualizar_sugestoes();
        let primeira = s.sugestoes().next().unwrap();
        assert_eq!(
            (primeira.a.as_str(), primeira.b.as_str()),
            ("10.0.0.1", "10.0.0.3")
        );
        assert_eq!(primeira.motivo(), "mesmo hostname lab-pc07");
        assert_eq!(s.rotulo_ip("10.0.0.3"), "10.0.0.3 (LAB-PC07)");
    }

    #[test]
    fn juntar_usa_o_nome_que_ja_existe_e_some_da_lista() {
        let mut s = sessao_com_dois_grupos();
        s.atualizar_sugestoes();
        assert_eq!(s.juntar("10.0.0.1", "10.0.0.2"), Juntar::SemNome);
        s.nomear("10.0.0.2", "Banco Master");
        assert_eq!(
            s.juntar("10.0.0.1", "10.0.0.2"),
            Juntar::Feito {
                nome: "Banco Master".into(),
                ip_nomeado: "10.0.0.1".into()
            }
        );
        assert_eq!(s.sugestoes().count(), 0, "mesmo grupo não é mais sugerido");

        s.nomear("10.0.0.3", "Pet Shop");
        assert_eq!(
            s.juntar("10.0.0.3", "10.0.0.1"),
            Juntar::Conflito {
                nome_a: "Pet Shop".into(),
                nome_b: "Banco Master".into()
            }
        );
    }

    #[test]
    fn dossie_junta_os_ips_do_grupo_e_lista_as_sugestoes() {
        let mut s = Sessao::default();
        s.agrupar(mensagem("10.0.0.1", b"oi"));
        s.agrupar(mensagem("10.0.0.1", b"oi "));
        s.agrupar(mensagem("10.0.0.2", b"oi"));
        s.agrupar(mensagem("10.0.0.3", b"Seu pet merece o melhor banho"));
        s.agrupar(mensagem("10.0.0.4", b"seu PET merece o melhor banho"));
        s.definir_hostname("10.0.0.2", host("PC-2"));
        s.nomear_varios(&["10.0.0.1", "10.0.0.2"], "Banco");
        let d = s.dossie("a".into(), "b".into());
        assert_eq!(d.total_mensagens, 5);
        assert_eq!(d.total_ips, 4);
        assert_eq!(d.grupos[0].nome.as_deref(), Some("Banco"));
        assert_eq!(d.grupos[0].ips, ["10.0.0.1", "10.0.0.2 (PC-2)"]);
        assert_eq!(d.grupos[0].frases.len(), 2);
        assert_eq!(d.grupos[0].frases[0].vezes, 2, "\"oi\" dos dois IPs somado");
        assert_eq!(d.grupos[0].frases[1].alertas, "espacos-nas-pontas");
        assert_eq!(d.grupos[1].nome, None);
        assert_eq!(d.sugestoes, ["10.0.0.3 e 10.0.0.4: 1 frase parecida"]);
        assert_eq!(s.com_alerta(), 1);
    }
}
