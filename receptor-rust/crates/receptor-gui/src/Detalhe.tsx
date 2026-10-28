// Detalhe da mensagem selecionada, com as mesmas abas da TUI. A aba
// Parecidos é do IP (não da mensagem): hostname e IPs do mesmo grupo.

import type { Detalhe as DetalheMsg, Parecidos } from "./tipos";
import { horaMs } from "./formato";

export const ABAS = ["Texto", "Hex", "JSON", "Alertas", "Info", "Parecidos"] as const;
export type Aba = (typeof ABAS)[number];

interface Props {
  aba: Aba;
  aoTrocarAba: (aba: Aba) => void;
  detalhe: DetalheMsg | null;
  parecidos: Parecidos | null;
  /** Junta o IP selecionado com `outro`. */
  aoJuntar: (outro: string) => void;
}

export function Detalhe({ aba, aoTrocarAba, detalhe, parecidos, aoJuntar }: Props) {
  return (
    <>
      <nav className="abas">
        {ABAS.map((a, i) => (
          <button
            key={a}
            className={a === aba ? "aba ativa" : "aba"}
            onClick={() => aoTrocarAba(a)}
          >
            <span className="atalho">{i + 1}</span> {a}
          </button>
        ))}
      </nav>
      <div className="conteudo-aba">
        {aba === "Parecidos" ? (
          parecidos ? (
            <ConteudoParecidos p={parecidos} aoJuntar={aoJuntar} />
          ) : (
            <p className="apagado">Selecione um IP.</p>
          )
        ) : detalhe ? (
          <ConteudoAba aba={aba as Exclude<Aba, "Parecidos">} d={detalhe} />
        ) : (
          <p className="apagado">Selecione um IP e uma mensagem.</p>
        )}
      </div>
    </>
  );
}

function ConteudoParecidos({ p, aoJuntar }: { p: Parecidos; aoJuntar: (outro: string) => void }) {
  return (
    <>
      <Campo
        rotulo="hostname"
        valor={p.hostname ? `${p.hostname} (por ${p.fonte})` : "não respondeu (NetBIOS, mDNS, DNS reverso)"}
      />
      <Campo rotulo="taxa" valor={`${p.por_minuto} msg/min`} />
      <Campo rotulo="grupo" valor={p.grupo ?? "(sem nome)"} />
      {p.sugestoes.length === 0 ? (
        <p className="apagado">Nenhum outro IP parecido (frases ou hostname).</p>
      ) : (
        <ul className="lista-parecidos">
          {p.sugestoes.map((s, i) => (
            <li key={s.outro}>
              <div className="parecido-titulo">
                <strong className="acento">
                  ≈ {s.outro}
                  {s.outro_hostname && ` (${s.outro_hostname})`}
                  {s.outro_grupo && ` [${s.outro_grupo}]`}
                </strong>
                <button onClick={() => aoJuntar(s.outro)}>
                  Juntar{i === 0 && <span className="atalho"> s</span>}
                </button>
              </div>
              <p>{s.motivo}</p>
              {s.frases.map((f) => (
                <div className="par-frases" key={f.deste}>
                  <span className="valor">{(f.similaridade * 100).toFixed(0)}%</span>
                  <div>
                    <div><span className="apagado">este: </span>{f.deste}</div>
                    <div><span className="apagado">outro: </span>{f.daquele}</div>
                  </div>
                </div>
              ))}
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

function ConteudoAba({ aba, d }: { aba: Exclude<Aba, "Parecidos">; d: DetalheMsg }) {
  switch (aba) {
    case "Texto":
      return (
        <>
          <pre className={d.bruto ? "texto bruto" : "texto"}>{d.texto}</pre>
          <Campo rotulo="tipo" valor={d.tipo} />
          {d.bruto && (
            <p className="apagado">
              Formato não reconhecido: mostrado como chegou. Veja Hex e JSON.
            </p>
          )}
        </>
      );
    case "Hex":
      return (
        <>
          {d.hex.length === 0 && <p className="apagado">(payload vazio)</p>}
          <pre className="hex">
            {d.hex.map((linha) => (
              <div key={linha.slice(0, 4)}>
                <span className="apagado">{linha.slice(0, 4)}</span>
                {linha.slice(4)}
              </div>
            ))}
          </pre>
          <p className="apagado">{d.tamanho} bytes</p>
        </>
      );
    case "JSON":
      return d.json ? (
        <pre className="json">{d.json.join("\n")}</pre>
      ) : (
        <p className="apagado">Não é JSON válido.</p>
      );
    case "Alertas":
      return d.alertas.length === 0 ? (
        <p className="sucesso">Nenhum alerta: nada indica informação escondida.</p>
      ) : (
        <ul className="lista-alertas">
          {d.alertas.map((a) => (
            <li key={a.rotulo}>
              <strong className="alerta">! {a.rotulo}</strong>
              <p>{a.descricao}</p>
            </li>
          ))}
        </ul>
      );
    case "Info":
      return (
        <>
          <Campo rotulo="origem" valor={d.origem} />
          <Campo rotulo="tamanho" valor={`${d.tamanho} bytes`} />
          <Campo rotulo="tipo" valor={d.tipo} />
          <Campo rotulo="recebida" valor={`${d.vezes} vez(es)`} />
          <Campo rotulo="primeira" valor={d.primeiro} />
          <Campo rotulo="última" valor={d.ultimo} />
          <p className="apagado">Últimas chegadas ({d.horarios.length}):</p>
          <pre className="horarios">{d.horarios.map(horaMs).join("\n")}</pre>
        </>
      );
  }
}

function Campo({ rotulo, valor }: { rotulo: string; valor: string }) {
  return (
    <div className="campo">
      <span className="apagado">{rotulo}</span>
      <span>{valor}</span>
    </div>
  );
}
