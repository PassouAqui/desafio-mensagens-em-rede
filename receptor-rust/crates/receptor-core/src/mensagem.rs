//! A mensagem recebida e a extração da frase do conteúdo bruto.

/// Como a frase foi obtida.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tipo {
    /// Texto legível (texto puro ou valor extraído de JSON).
    Frase,
    /// Conteúdo não reconhecido, mostrado como veio para inspeção manual.
    Bruto,
}

impl Tipo {
    pub fn rotulo(self) -> &'static str {
        match self {
            Tipo::Frase => "frase",
            Tipo::Bruto => "bruto",
        }
    }
}

/// Uma mensagem capturada da rede.
#[derive(Clone, Debug)]
pub struct Mensagem {
    pub ip_origem: String,
    pub origem: String, // ip:porta
    pub texto: String,
    pub tipo: Tipo,
    pub horario: String,
}

const CHAVES: [&str; 5] = ["frase", "mensagem", "message", "texto", "text"];

/// Extrai a frase. Texto puro vira [`Tipo::Frase`]; JSON com chave conhecida tem
/// o valor extraído; o resto é devolvido bruto ([`Tipo::Bruto`]) — nada é descartado.
pub fn extrair(bruto: &str) -> (String, Tipo) {
    let t = bruto.trim();
    if t.starts_with('{') {
        for chave in CHAVES {
            if let Some(v) = valor_json(t, chave) {
                return (v, Tipo::Frase);
            }
        }
        return (t.to_string(), Tipo::Bruto);
    }
    (t.to_string(), Tipo::Frase)
}

/// Busca simples de `"chave": "valor"` em um texto JSON, sem dependências.
pub fn valor_json(payload: &str, chave: &str) -> Option<String> {
    let needle = format!("\"{chave}\"");
    let pos = payload.find(&needle)? + needle.len();
    let resto = &payload[pos..];
    let colon = resto.find(':')?;
    let depois = resto[colon + 1..].trim_start();
    let mut chars = depois.chars();
    if chars.next()? != '"' {
        return None; // só tratamos valores string
    }
    let mut out = String::new();
    let mut esc = false;
    for c in chars {
        if esc {
            out.push(c);
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c == '"' {
            return Some(out);
        } else {
            out.push(c);
        }
    }
    None
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn texto_puro_vira_frase() {
        let (t, tipo) = extrair("Seu patrimonio merece protecao");
        assert_eq!(t, "Seu patrimonio merece protecao");
        assert_eq!(tipo, Tipo::Frase);
    }

    #[test]
    fn json_conhecido_extrai_valor() {
        let (t, tipo) = extrair(r#"{"frase":"Hoje o ceu esta bonito"}"#);
        assert_eq!(t, "Hoje o ceu esta bonito");
        assert_eq!(tipo, Tipo::Frase);
    }

    #[test]
    fn json_desconhecido_vira_bruto() {
        let (_t, tipo) = extrair(r#"{"x":"y"}"#);
        assert_eq!(tipo, Tipo::Bruto);
    }

    #[test]
    fn valor_com_aspas_escapadas() {
        assert_eq!(
            valor_json(r#"{"frase":"diz \"oi\" pra todos"}"#, "frase").as_deref(),
            Some(r#"diz "oi" pra todos"#)
        );
    }
}
