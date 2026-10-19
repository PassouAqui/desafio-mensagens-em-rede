//! A mensagem recebida: o payload original, exatamente como chegou, e uma
//! interpretação legível dele com alertas do que pode estar escondido.
//!
//! Regra: **guardar o original, mostrar o interpretado, sinalizar o suspeito**.
//! A interpretação só ajuda a ler; o payload completo vai sempre para o CSV.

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

/// Algo no payload que pode esconder informação ou que a interpretação não
/// mostra por inteiro. Não bloqueia nada: só chama a atenção de quem analisa.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Alerta {
    /// Datagrama sem nenhum byte.
    Vazia,
    /// Só espaços, tabs ou quebras de linha (podem codificar bits).
    SoEspacos,
    /// Espaços ou tabs no começo ou no fim (invisíveis na tela).
    EspacosNasPontas,
    /// Bytes que não são UTF-8 válido (aparecem como `�`; o original está no hex).
    Utf8Invalido,
    /// Caracteres de controle como ESC ou BEL (mostrados como `\x1b`).
    Controle,
    /// Caracteres invisíveis: largura zero, bidi, BOM... (mostrados como `\u{200b}`).
    Invisiveis,
    /// Uma mesma palavra mistura alfabetos (ex.: latino com cirílico, homóglifos).
    AlfabetosMisturados,
    /// Trecho longo com cara de base64 ou hexadecimal.
    PareceCodificado,
    /// JSON com campos além da frase mostrada (os valores estão no payload).
    JsonCamposExtras(Vec<String>),
    /// JSON com mais de uma chave de frase; só a primeira é mostrada.
    JsonVariasChaves(Vec<String>),
}

impl Alerta {
    /// Explicação para quem analisa: o que foi visto e onde conferir o original.
    pub fn descricao(&self) -> String {
        match self {
            Alerta::Vazia => "Datagrama sem nenhum byte.".into(),
            Alerta::SoEspacos => {
                "Só espaços, tabs ou quebras de linha: podem codificar bits (veja o Hex).".into()
            }
            Alerta::EspacosNasPontas => {
                "Espaços ou tabs no começo ou no fim, invisíveis na tela (veja o Hex).".into()
            }
            Alerta::Utf8Invalido => {
                "Bytes que não são UTF-8 aparecem como �; os originais estão no Hex.".into()
            }
            Alerta::Controle => {
                "Caracteres de controle (ESC, BEL...) mostrados como \\x1b para não agir no terminal."
                    .into()
            }
            Alerta::Invisiveis => {
                "Caracteres invisíveis (largura zero, bidi, BOM) mostrados como \\u{200b}.".into()
            }
            Alerta::AlfabetosMisturados => {
                "Palavra mistura alfabetos (ex.: \"а\" cirílico no lugar de \"a\"): homóglifo."
                    .into()
            }
            Alerta::PareceCodificado => {
                "Trecho longo com cara de base64 ou hexadecimal: pode ser dado codificado.".into()
            }
            Alerta::JsonCamposExtras(c) => format!(
                "O JSON tem campos além da frase mostrada: {} (veja a aba JSON).",
                c.join(", ")
            ),
            Alerta::JsonVariasChaves(c) => format!(
                "O JSON tem mais de uma chave de frase ({}); só a primeira é mostrada.",
                c.join(", ")
            ),
        }
    }

    /// Rótulo curto, usado na tela, no CSV e no dossiê.
    pub fn rotulo(&self) -> String {
        match self {
            Alerta::Vazia => "vazia".into(),
            Alerta::SoEspacos => "so-espacos".into(),
            Alerta::EspacosNasPontas => "espacos-nas-pontas".into(),
            Alerta::Utf8Invalido => "utf8-invalido".into(),
            Alerta::Controle => "controle".into(),
            Alerta::Invisiveis => "invisiveis".into(),
            Alerta::AlfabetosMisturados => "alfabetos-misturados".into(),
            Alerta::PareceCodificado => "parece-codificado".into(),
            Alerta::JsonCamposExtras(c) => format!("json-campos-extras({})", c.join(",")),
            Alerta::JsonVariasChaves(c) => format!("json-varias-chaves({})", c.join(",")),
        }
    }
}

/// Junta os rótulos de vários alertas (vazio se não houver nenhum).
pub fn rotulos(alertas: &[Alerta]) -> String {
    alertas
        .iter()
        .map(Alerta::rotulo)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Uma mensagem capturada da rede.
#[derive(Clone, Debug)]
pub struct Mensagem {
    pub ip_origem: String,
    pub origem: String, // ip:porta
    /// Bytes exatamente como chegaram no datagrama.
    pub payload: Vec<u8>,
    /// Interpretação legível do payload (pode omitir partes; ver `alertas`).
    pub texto: String,
    pub tipo: Tipo,
    pub alertas: Vec<Alerta>,
    pub horario: String,
}

/// Resultado de [`interpretar`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interpretacao {
    pub texto: String,
    pub tipo: Tipo,
    pub alertas: Vec<Alerta>,
}

const CHAVES: [&str; 5] = ["frase", "mensagem", "message", "texto", "text"];

/// Interpreta o payload para exibição, sem descartar nada em silêncio.
///
/// Texto puro é mostrado inteiro (sem cortar espaços). JSON com chave conhecida
/// no nível de cima tem o valor extraído, com escapes como `ê` já
/// decodificados; os demais campos viram alerta. O resto é mostrado bruto
/// ([`Tipo::Bruto`]). Controles e invisíveis saem como marcas visíveis.
pub fn interpretar(payload: &[u8]) -> Interpretacao {
    let mut alertas = Vec::new();
    if payload.is_empty() {
        alertas.push(Alerta::Vazia);
        return Interpretacao {
            texto: String::new(),
            tipo: Tipo::Bruto,
            alertas,
        };
    }

    let bruto = String::from_utf8_lossy(payload);
    if std::str::from_utf8(payload).is_err() {
        alertas.push(Alerta::Utf8Invalido);
    }
    if bruto.chars().all(char::is_whitespace) {
        alertas.push(Alerta::SoEspacos);
    } else if bruto.starts_with(char::is_whitespace) || bruto.ends_with(char::is_whitespace) {
        alertas.push(Alerta::EspacosNasPontas);
    }

    let mut tipo = Tipo::Frase;
    let mut texto = bruto.to_string();
    if bruto.trim_start().starts_with('{') {
        match frase_json(&bruto) {
            Some((valor, extras)) => {
                alertas.extend(extras);
                texto = valor;
            }
            None => tipo = Tipo::Bruto,
        }
    }
    if alertas.contains(&Alerta::SoEspacos) {
        tipo = Tipo::Bruto;
    }

    // Os caracteres podem estar no payload ou só aparecer depois de decodificar
    // o JSON (`\u200b`), então a análise olha os dois.
    for alvo in [bruto.as_ref(), texto.as_str()] {
        analisar_caracteres(alvo, &mut alertas);
    }

    Interpretacao {
        texto: neutralizar(&texto),
        tipo,
        alertas,
    }
}

/// Valor da primeira chave de frase de um objeto JSON válido, com alertas sobre
/// o que mais o objeto contém. `None` se não for objeto ou não tiver a chave.
fn frase_json(payload: &str) -> Option<(String, Vec<Alerta>)> {
    let serde_json::Value::Object(objeto) = serde_json::from_str(payload).ok()? else {
        return None;
    };
    let valor = CHAVES
        .iter()
        .find_map(|chave| objeto.get(*chave)?.as_str())?
        .to_string();

    let mut alertas = Vec::new();
    let conhecidas: Vec<String> = objeto
        .keys()
        .filter(|k| CHAVES.contains(&k.as_str()))
        .cloned()
        .collect();
    if conhecidas.len() > 1 {
        alertas.push(Alerta::JsonVariasChaves(conhecidas));
    }
    let extras: Vec<String> = objeto
        .keys()
        .filter(|k| !CHAVES.contains(&k.as_str()))
        .map(|k| neutralizar(k))
        .collect();
    if !extras.is_empty() {
        alertas.push(Alerta::JsonCamposExtras(extras));
    }
    Some((valor, alertas))
}

fn analisar_caracteres(texto: &str, alertas: &mut Vec<Alerta>) {
    let mut adicionar = |alerta: Alerta| {
        if !alertas.contains(&alerta) {
            alertas.push(alerta);
        }
    };
    if texto.chars().any(|c| c.is_control() && !c.is_whitespace()) {
        adicionar(Alerta::Controle);
    }
    if texto.chars().any(invisivel) {
        adicionar(Alerta::Invisiveis);
    }
    let palavras: Vec<&str> = texto.split_whitespace().collect();
    if palavras.iter().any(|p| mistura_alfabetos(p)) {
        adicionar(Alerta::AlfabetosMisturados);
    }
    if palavras.iter().any(|p| parece_codificado(p)) {
        adicionar(Alerta::PareceCodificado);
    }
}

/// Caracteres que não ocupam espaço na tela ou mudam a direção do texto.
fn invisivel(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}' | '\u{1160}'
        | '\u{17B4}' | '\u{17B5}' | '\u{180B}'..='\u{180E}'
        | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}'
        | '\u{2060}'..='\u{206F}' | '\u{3164}' | '\u{FE00}'..='\u{FE0E}'
        | '\u{FEFF}' | '\u{FFA0}' | '\u{FFF0}'..='\u{FFF8}'
        | '\u{E0000}'..='\u{E0FFF}')
}

/// Uma palavra com letras latinas e também cirílicas ou gregas, como `Bаnco`
/// (com "а" cirílico), que parece idêntica a uma palavra normal.
fn mistura_alfabetos(palavra: &str) -> bool {
    let latino = palavra
        .chars()
        .any(|c| c.is_ascii_alphabetic() || ('\u{00C0}'..='\u{024F}').contains(&c));
    let outro = palavra
        .chars()
        .any(|c| ('\u{0370}'..='\u{03FF}').contains(&c) || ('\u{0400}'..='\u{04FF}').contains(&c));
    latino && outro
}

/// Trecho longo só com caracteres de base64 (com maiúsculas, minúsculas e
/// dígitos) ou só hexadecimal.
fn parece_codificado(palavra: &str) -> bool {
    let p = palavra.trim_matches(|c: char| matches!(c, '"' | '\'' | ',' | '.' | ':' | ';'));
    let digito = p.chars().any(|c| c.is_ascii_digit());
    let hex = p.len() >= 16
        && p.len() % 2 == 0
        && p.chars().all(|c| c.is_ascii_hexdigit())
        && digito
        && p.chars().any(|c| c.is_ascii_alphabetic());
    let base64 = p.len() >= 20
        && p.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=' | '-' | '_'))
        && digito
        && p.chars().any(|c| c.is_ascii_uppercase())
        && p.chars().any(|c| c.is_ascii_lowercase());
    hex || base64
}

/// Troca o que não aparece ou mexe no terminal por uma marca visível:
/// controles (ESC, BEL, CR...) viram `\x1b` e invisíveis (largura zero, bidi,
/// BOM...) viram `\u{200b}`. Um emissor malicioso poderia mandar sequências ANSI
/// que, gravadas cruas no CSV, seriam executadas por quem abrisse o arquivo com
/// `cat`, ou esconder dados em caracteres que a tela não mostra. Assim a
/// evidência fica registrada, mas sem efeito e à vista.
pub fn neutralizar(texto: &str) -> String {
    let mut saida = String::with_capacity(texto.len());
    for c in texto.chars() {
        match c {
            '\n' => saida.push_str("\\n"),
            '\r' => saida.push_str("\\r"),
            '\t' => saida.push_str("\\t"),
            c if c.is_control() => saida.push_str(&format!("\\x{:02x}", u32::from(c))),
            c if invisivel(c) => saida.push_str(&format!("\\u{{{:x}}}", u32::from(c))),
            c => saida.push(c),
        }
    }
    saida
}

#[cfg(test)]
mod testes {
    use super::*;

    fn extrair(payload: &str) -> (String, Tipo) {
        let i = interpretar(payload.as_bytes());
        (i.texto, i.tipo)
    }

    fn alertas(payload: &[u8]) -> Vec<String> {
        interpretar(payload)
            .alertas
            .iter()
            .map(Alerta::rotulo)
            .collect()
    }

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
        let (t, _) = extrair(r#"{"frase":"diz \"oi\" pra todos"}"#);
        assert_eq!(t, r#"diz "oi" pra todos"#);
    }

    #[test]
    fn json_com_escape_unicode_e_decodificado() {
        // `json.dumps` do Python gera assim por padrão (ensure_ascii).
        let (t, tipo) = extrair(r#"{"frase":"voc\u00ea est\u00e1 aqui \ud83d\ude00"}"#);
        assert_eq!(t, "você está aqui 😀");
        assert_eq!(tipo, Tipo::Frase);
    }

    #[test]
    fn json_invalido_ou_chave_aninhada_vira_bruto() {
        for payload in [
            r#"{"frase": sem aspas}"#,
            r#"{"frase":"nunca fecha"#,
            r#"{"x":{"frase":"aninhado"}}"#,
            r#"{"frase":42}"#,
        ] {
            let (t, tipo) = extrair(payload);
            assert_eq!(tipo, Tipo::Bruto, "{payload}");
            assert_eq!(t, payload);
        }
    }

    #[test]
    fn caracteres_de_controle_viram_marca_visivel() {
        let (t, tipo) = extrair("cor \x1b[31mVERMELHO\x1b[0m titulo \x1b]0;X\x07 fim");
        assert_eq!(t, r"cor \x1b[31mVERMELHO\x1b[0m titulo \x1b]0;X\x07 fim");
        assert_eq!(tipo, Tipo::Frase);
        assert!(!t.chars().any(char::is_control));
    }

    #[test]
    fn controles_dentro_do_json_e_no_bruto_tambem_sao_neutralizados() {
        let (t, _) = extrair(r#"{"frase":"a\u001b[2Jb\nc"}"#);
        assert_eq!(t, r"a\x1b[2Jb\nc");
        let (t, tipo) = extrair("{\"x\":\"\x1b[2J\"}");
        assert_eq!(tipo, Tipo::Bruto);
        assert!(!t.chars().any(char::is_control));
    }

    #[test]
    fn acentos_e_emoji_nao_sao_alterados() {
        assert_eq!(neutralizar("você está 😀"), "você está 😀");
    }

    // Formas de esconder informação (H1–H9): nada pode sumir em silêncio.

    #[test]
    fn h1_json_com_campo_extra_gera_alerta() {
        let i = interpretar(br#"{"frase":"bom dia","pista":"SENHA=1234"}"#);
        assert_eq!(i.texto, "bom dia");
        assert_eq!(
            i.alertas,
            vec![Alerta::JsonCamposExtras(vec!["pista".into()])]
        );
    }

    #[test]
    fn h2_json_com_duas_chaves_de_frase_gera_alerta() {
        let i = interpretar(br#"{"frase":"visivel","mensagem":"SEGREDO"}"#);
        assert_eq!(i.texto, "visivel");
        assert_eq!(
            i.alertas,
            vec![Alerta::JsonVariasChaves(vec![
                "frase".into(),
                "mensagem".into()
            ])]
        );
    }

    #[test]
    fn h3_largura_zero_fica_visivel_e_gera_alerta() {
        let i = interpretar("oi\u{200b}\u{200c}".as_bytes());
        assert_eq!(i.texto, r"oi\u{200b}\u{200c}");
        assert_eq!(i.alertas, vec![Alerta::Invisiveis]);
    }

    #[test]
    fn h3_largura_zero_escondida_no_json_tambem() {
        let i = interpretar(br#"{"frase":"oi\u200b"}"#);
        assert_eq!(i.texto, r"oi\u{200b}");
        assert!(i.alertas.contains(&Alerta::Invisiveis));
    }

    #[test]
    fn h4_bidi_fica_visivel_e_gera_alerta() {
        let i = interpretar("arquivo \u{202e}txt.exe".as_bytes());
        assert_eq!(i.texto, r"arquivo \u{202e}txt.exe");
        assert_eq!(i.alertas, vec![Alerta::Invisiveis]);
    }

    #[test]
    fn h5_espacos_no_fim_sao_mantidos_e_geram_alerta() {
        let i = interpretar(b"frase \t ");
        assert_eq!(i.texto, r"frase \t ");
        assert_eq!(i.alertas, vec![Alerta::EspacosNasPontas]);
    }

    #[test]
    fn h6_mensagem_so_com_espacos_ou_vazia_nao_some() {
        let i = interpretar(b"  \t ");
        assert_eq!(i.tipo, Tipo::Bruto);
        assert_eq!(i.alertas, vec![Alerta::SoEspacos]);
        assert_eq!(alertas(b""), ["vazia"]);
    }

    #[test]
    fn h7_homoglifo_cirilico_gera_alerta() {
        assert_eq!(
            alertas("B\u{0430}nco Master".as_bytes()),
            ["alfabetos-misturados"]
        );
        assert!(alertas("Banco Master".as_bytes()).is_empty());
        assert!(alertas("Москва и Banco".as_bytes()).is_empty()); // palavras separadas
    }

    #[test]
    fn h9_bytes_que_nao_sao_utf8_geram_alerta() {
        assert!(alertas("informação".as_bytes()).is_empty());
        let latin1 = b"informa\xe7\xe3o";
        assert_eq!(alertas(latin1), ["utf8-invalido"]);
    }

    #[test]
    fn trecho_com_cara_de_base64_ou_hex_gera_alerta() {
        assert_eq!(
            alertas(b"chave U2VuaGEgc2VjcmV0YTEyMw=="),
            ["parece-codificado"]
        );
        assert_eq!(alertas(b"id 4f6c61204d756e646f21"), ["parece-codificado"]);
        assert!(alertas(b"Aqui, cada centavo seu rende mais").is_empty());
    }

    #[test]
    fn frases_normais_do_emissor_nao_geram_alerta() {
        for frase in [
            "Aqui, cada centavo seu rende mais do que você imagina",
            "Guardar hoje é colher amanhã; o cofre nunca descansa",
            r#"{"frase":"Já é sexta na cabeça, mas ainda é quarta"}"#,
            "Coração ❤️ e família 😀",
        ] {
            assert!(alertas(frase.as_bytes()).is_empty(), "{frase}");
        }
    }

    #[test]
    fn todo_alerta_tem_descricao() {
        let todos = [
            Alerta::Vazia,
            Alerta::SoEspacos,
            Alerta::EspacosNasPontas,
            Alerta::Utf8Invalido,
            Alerta::Controle,
            Alerta::Invisiveis,
            Alerta::AlfabetosMisturados,
            Alerta::PareceCodificado,
            Alerta::JsonCamposExtras(vec!["pista".into()]),
            Alerta::JsonVariasChaves(vec!["frase".into(), "texto".into()]),
        ];
        for alerta in todos {
            assert!(alerta.descricao().len() > 20, "{alerta:?}");
        }
        assert!(Alerta::JsonCamposExtras(vec!["pista".into()])
            .descricao()
            .contains("pista"));
    }
}
