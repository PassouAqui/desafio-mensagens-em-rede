// Detalhe da mensagem selecionada, com as mesmas abas da TUI.

import type { Detalhe as DetalheMsg } from "./tipos";
import { horaMs } from "./formato";

export const ABAS = ["Texto", "Hex", "JSON", "Alertas", "Info"] as const;
export type Aba = (typeof ABAS)[number];

interface Props {
  aba: Aba;
  aoTrocarAba: (aba: Aba) => void;
  detalhe: DetalheMsg | null;
}

export function Detalhe({ aba, aoTrocarAba, detalhe }: Props) {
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
        {detalhe ? (
          <ConteudoAba aba={aba} d={detalhe} />
        ) : (
          <p className="apagado">Selecione um IP e uma mensagem.</p>
        )}
      </div>
    </>
  );
}

function ConteudoAba({ aba, d }: { aba: Aba; d: DetalheMsg }) {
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
