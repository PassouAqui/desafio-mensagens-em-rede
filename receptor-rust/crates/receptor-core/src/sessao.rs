//! Estado de uma captura, independente de interface: agrupa as mensagens por
//! IP e por payload exato, guarda os nomes dados aos IPs e monta o dossiê.
//! A TUI e a GUI usam a mesma sessão.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Arc;

use crate::dossie::{Dossie, FraseDossie, GrupoDossie};
use crate::mensagem::{rotulos, Alerta, Mensagem, Tipo};

/// Quantos horários de chegada cada payload guarda.
pub const HORARIOS_GUARDADOS: usize = 50;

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

#[derive(Default)]
pub struct Sessao {
    /// Mensagens por IP, na ordem em que cada payload apareceu pela primeira vez.
    pub grupos: BTreeMap<String, Vec<MensagemAgrupada>>,
    /// Índice por IP: payload exato -> posição em `grupos`. Busca em tempo
    /// constante: com busca linear, uma inundação de frases diferentes ficava
    /// cada vez mais lenta.
    posicoes: HashMap<String, HashMap<Arc<[u8]>, usize>>,
    /// Nome dado a cada IP (o grupo que você deduziu).
    pub identificacoes: BTreeMap<String, String>,
    /// Total de datagramas recebidos (com repetições).
    pub total: u64,
}

impl Sessao {
    /// Soma a mensagem à linha do mesmo payload no grupo do IP, ou cria uma nova.
    pub fn agrupar(&mut self, m: Mensagem) -> Posicao {
        self.total += 1;
        let ip = m.ip_origem.clone();
        let lista = self.grupos.entry(ip.clone()).or_default();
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
        Posicao {
            ip,
            indice,
            nova: true,
        }
    }

    /// Mensagens de um IP (vazio se o IP não mandou nada).
    pub fn mensagens(&self, ip: &str) -> &[MensagemAgrupada] {
        self.grupos.get(ip).map_or(&[], Vec::as_slice)
    }

    /// Dá um nome ao IP; um nome vazio (ou só espaços) remove a identificação.
    /// Devolve o nome gravado, se houver.
    pub fn nomear(&mut self, ip: &str, nome: &str) -> Option<String> {
        let nome = nome.trim();
        if nome.is_empty() {
            self.identificacoes.remove(ip);
            None
        } else {
            self.identificacoes.insert(ip.to_string(), nome.to_string());
            Some(nome.to_string())
        }
    }

    /// Quantas mensagens distintas têm pelo menos um alerta.
    pub fn com_alerta(&self) -> usize {
        self.grupos
            .values()
            .flatten()
            .filter(|m| !m.alertas.is_empty())
            .count()
    }

    /// Dossiê com o estado atual da captura.
    pub fn dossie(&self, inicio: String, gerado_em: String) -> Dossie {
        let grupos = self
            .grupos
            .iter()
            .map(|(ip, mensagens)| GrupoDossie {
                ip: ip.clone(),
                nome: self.identificacoes.get(ip).cloned(),
                frases: mensagens
                    .iter()
                    .map(|m| FraseDossie {
                        texto: m.texto.clone(),
                        vezes: m.vezes,
                        ultimo: m.ultimo.clone(),
                        bruto: m.tipo == Tipo::Bruto,
                        alertas: rotulos(&m.alertas),
                    })
                    .collect(),
            })
            .collect();
        Dossie {
            inicio,
            gerado_em,
            total_mensagens: self.total,
            grupos,
        }
    }
}

#[cfg(test)]
mod testes {
    use std::time::{Duration, Instant};

    use super::*;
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
        let tempo = inicio.elapsed();

        assert_eq!(s.mensagens("10.0.0.1").len(), 20_000);
        assert_eq!(s.mensagens("10.0.0.1")[7].vezes, 2);
        assert!(tempo < Duration::from_secs(2), "agrupar levou {tempo:?}");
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
    fn nomear_e_remover_com_nome_vazio() {
        let mut s = Sessao::default();
        assert_eq!(s.nomear("10.0.0.1", "  Banco  "), Some("Banco".into()));
        assert_eq!(s.identificacoes["10.0.0.1"], "Banco");
        assert_eq!(s.nomear("10.0.0.1", "   "), None);
        assert!(s.identificacoes.is_empty());
    }

    #[test]
    fn dossie_reflete_grupos_nomes_e_alertas() {
        let mut s = Sessao::default();
        s.agrupar(mensagem("10.0.0.1", b"oi"));
        s.agrupar(mensagem("10.0.0.1", b"oi "));
        s.nomear("10.0.0.1", "Banco");
        let d = s.dossie("a".into(), "b".into());
        assert_eq!(d.total_mensagens, 2);
        assert_eq!(d.grupos[0].nome.as_deref(), Some("Banco"));
        assert_eq!(d.grupos[0].frases[1].alertas, "espacos-nas-pontas");
        assert_eq!(s.com_alerta(), 1);
    }
}
