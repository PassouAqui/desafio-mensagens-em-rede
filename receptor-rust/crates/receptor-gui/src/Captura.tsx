// Tela de captura: três colunas (IPs → mensagens → detalhe), gráficos e rodapé,
// como o modo avançado da TUI.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import * as api from "./api";
import { ABAS, Detalhe, type Aba } from "./Detalhe";
import { Divisoria, LAYOUT_PADRAO, LIMITES, limitar, useLayout } from "./Divisoria";
import { adicionar, Grafico } from "./Grafico";
import { ListaVirtual } from "./ListaVirtual";
import { decorrido, horaMs, humano } from "./formato";
import type {
  Detalhe as DetalheMsg,
  InfoCaptura,
  Lote,
  Origem,
  Parecidos,
  ResumoMensagem,
} from "./tipos";

interface Grupo {
  ip: string;
  nome: string | null;
  mensagens: ResumoMensagem[];
}

type Foco = "ips" | "mensagens" | "detalhe";
const ORDEM_FOCO: Foco[] = ["ips", "mensagens", "detalhe"];

interface Series {
  cpu: number[];
  memoria: number[];
  mensagens: number[];
  bytes: number[];
}

interface Props {
  info: InfoCaptura | null;
  versao: string;
  aoNovaCaptura: () => void;
}

/** Aplica um lote do backend: só copia os grupos que mudaram. */
function aplicarLote(anterior: Map<string, Grupo>, lote: Lote): Map<string, Grupo> {
  const proximo = new Map(anterior);
  const copiados = new Set<string>();
  for (const r of lote.atualizadas) {
    if (!copiados.has(r.ip)) {
      const g = proximo.get(r.ip);
      proximo.set(
        r.ip,
        g ? { ...g, mensagens: g.mensagens.slice() } : { ip: r.ip, nome: null, mensagens: [] },
      );
      copiados.add(r.ip);
    }
    proximo.get(r.ip)!.mensagens[r.indice] = r;
  }
  return proximo;
}

export function Captura({ info, versao, aoNovaCaptura }: Props) {
  const [grupos, setGrupos] = useState<Map<string, Grupo>>(new Map());
  const [total, setTotal] = useState(0);
  const [comAlerta, setComAlerta] = useState(0);
  const [capturando, setCapturando] = useState(true);
  const [ipSel, setIpSel] = useState(0);
  const [msgSel, setMsgSel] = useState(0);
  const [foco, setFoco] = useState<Foco>("ips");
  const [aba, setAba] = useState<Aba>("Texto");
  const [detalhe, setDetalhe] = useState<DetalheMsg | null>(null);
  const [series, setSeries] = useState<Series>({ cpu: [], memoria: [], mensagens: [], bytes: [] });
  const [ultimoBytes, setUltimoBytes] = useState(0);
  const [memoriaJanela, setMemoriaJanela] = useState<number | null>(null);
  const [status, setStatus] = useState("Capturando... selecione um IP e Enter para nomear.");
  const [nomeando, setNomeando] = useState<string | null>(null);
  /** Outro IP que recebe o nome junto (ao aceitar uma sugestão sem nomes). */
  const [nomearTambem, setNomearTambem] = useState<string | null>(null);
  const [origens, setOrigens] = useState<Map<string, Origem>>(new Map());
  const [parecidos, setParecidos] = useState<Parecidos | null>(null);
  const [segundos, setSegundos] = useState(0);

  const ips = useMemo(() => [...grupos.keys()].sort(), [grupos]);
  const ipAtual = ips[ipSel] ?? null;
  const mensagens = (ipAtual && grupos.get(ipAtual)?.mensagens) || [];
  const nomeDe = (ip: string) => origens.get(ip)?.grupo ?? grupos.get(ip)?.nome ?? null;
  const totalGrupos = new Set(ips.map(nomeDe).filter((n) => n !== null)).size;

  // A seleção atual, para o listener de lotes (que não vê o estado novo).
  const selecao = useRef<{ ip: string | null; indice: number }>({ ip: null, indice: 0 });

  // Tamanho dos quadros, ajustável pelas divisórias e salvo entre aberturas.
  const [layout, mudarLayout] = useLayout();
  const partida = useRef(layout);
  const comecarArraste = () => (partida.current = layout);
  selecao.current = { ip: ipAtual, indice: msgSel };

  const atualizarDetalhe = useCallback(() => {
    const { ip, indice } = selecao.current;
    if (ip === null) return setDetalhe(null);
    api.detalhe(ip, indice).then(setDetalhe);
  }, []);

  const atualizarParecidos = useCallback(() => {
    const { ip } = selecao.current;
    if (ip === null) return setParecidos(null);
    api.parecidos(ip).then(setParecidos);
  }, []);

  // Estado inicial (inclusive se a janela recarregar no meio da captura).
  useEffect(() => {
    api.resumo().then((r) => {
      setGrupos(new Map(r.grupos.map((g) => [g.ip, g])));
      setTotal(r.total);
      setComAlerta(r.com_alerta);
      setCapturando(r.capturando);
    });
  }, []);

  useEffect(() => {
    const desligar = [
      api.aoReceberLote((lote) => {
        setGrupos((g) => aplicarLote(g, lote));
        setTotal(lote.total);
        setComAlerta(lote.com_alerta);
        if (lote.erro_csv) setStatus(`ERRO ao gravar o CSV (mensagens podem faltar): ${lote.erro_csv}`);
        const { ip, indice } = selecao.current;
        if (lote.atualizadas.some((r) => r.ip === ip && r.indice === indice)) atualizarDetalhe();
      }),
      api.aoReceberOrigens((lista) => {
        setOrigens(new Map(lista.map((o) => [o.ip, o])));
        atualizarParecidos();
      }),
      api.aoMedirRecursos((r) => {
        setSeries((s) => ({
          cpu: adicionar(s.cpu, r.cpu_processo),
          memoria: adicionar(s.memoria, r.memoria_processo / (1024 * 1024)),
          mensagens: adicionar(s.mensagens, r.mensagens_por_segundo),
          bytes: adicionar(s.bytes, r.bytes_por_segundo),
        }));
        setUltimoBytes(r.bytes_por_segundo);
        setMemoriaJanela(r.memoria_janela);
      }),
    ];
    return () => desligar.forEach((p) => p.then((f) => f()));
  }, [atualizarDetalhe, atualizarParecidos]);

  // Relógio do cabeçalho, contado do início da captura (e não de quando a
  // janela abriu, para não zerar se ela recarregar). Para junto com a captura.
  useEffect(() => {
    const inicio = info ? Date.parse(info.inicio) : Date.now();
    const atualizar = () => setSegundos(Math.max(0, Math.floor((Date.now() - inicio) / 1000)));
    atualizar();
    if (!capturando) return;
    const id = setInterval(atualizar, 1000);
    return () => clearInterval(id);
  }, [capturando, info]);

  // Detalhe acompanha a seleção; a primeira mensagem do IP aparece sozinha.
  useEffect(atualizarDetalhe, [ipAtual, msgSel, mensagens.length > 0, atualizarDetalhe]);
  useEffect(atualizarParecidos, [ipAtual, atualizarParecidos]);

  const moverIp = (passo: number) => {
    const novo = Math.min(Math.max(ipSel + passo, 0), Math.max(ips.length - 1, 0));
    if (novo !== ipSel) {
      setIpSel(novo);
      setMsgSel(0);
    }
  };
  const moverMensagem = (passo: number) =>
    setMsgSel((m) => Math.min(Math.max(m + passo, 0), Math.max(mensagens.length - 1, 0)));

  const parar = async () => {
    await api.pararCaptura();
    setCapturando(false);
    setStatus("Captura parada. Os dados continuam aqui: navegue, nomeie ou gere o dossiê.");
  };

  const dossie = async () => {
    try {
      setStatus(`Dossiê PDF salvo em ${await api.gerarDossie()}`);
    } catch (e) {
      setStatus(`Erro ao gerar o dossiê: ${e}`);
    }
  };

  /** Mostra o nome novo na hora (o evento `origens` confirma em até 1 s). */
  const mostrarNome = (lista: string[], nome: string | null) => {
    setGrupos((g) => {
      const proximo = new Map(g);
      for (const ip of lista) {
        const grupo = proximo.get(ip);
        if (grupo) proximo.set(ip, { ...grupo, nome });
      }
      return proximo;
    });
    setOrigens((o) => {
      const proximo = new Map(o);
      for (const ip of lista) {
        const origem = proximo.get(ip);
        if (origem) proximo.set(ip, { ...origem, grupo: nome });
      }
      return proximo;
    });
    atualizarParecidos();
  };

  const salvarNome = async () => {
    if (ipAtual === null || nomeando === null) return;
    const lista = nomearTambem ? [ipAtual, nomearTambem] : [ipAtual];
    try {
      const nome = await api.nomearIp(ipAtual, nomeando, nomearTambem);
      mostrarNome(lista, nome);
      const quem = lista.join(" e ");
      setStatus(nome ? `${quem} identificado(s) como "${nome}".` : `Identificação de ${quem} removida.`);
    } catch (e) {
      setStatus(`Erro ao salvar a identificação: ${e}`);
    }
    setNomeando(null);
    setNomearTambem(null);
  };

  /** Junta o IP selecionado com `outro` (a sugestão mais forte, na tecla s). */
  const juntar = async (outro: string | null | undefined) => {
    if (ipAtual === null) return;
    if (!outro) return setStatus(`Nenhuma sugestão para ${ipAtual}.`);
    try {
      const r = await api.juntar(ipAtual, outro);
      if (r.resultado === "feito") {
        mostrarNome([r.ip_nomeado], r.nome);
        setStatus(`${r.ip_nomeado} entrou no grupo "${r.nome}".`);
      } else if (r.resultado === "sem_nome") {
        setNomearTambem(outro);
        setNomeando("");
        setStatus(`Nome do grupo de ${ipAtual} e ${outro} (Enter salva, Esc cancela).`);
      } else {
        setStatus(
          `${ipAtual} é "${r.nome_a}" e ${outro} é "${r.nome_b}": renomeie um deles com Enter para juntar.`,
        );
      }
    } catch (e) {
      setStatus(`Erro ao juntar: ${e}`);
    }
  };

  // Atalhos de teclado iguais aos da TUI (fora da caixa de nome).
  useEffect(() => {
    const aoTeclar = (e: KeyboardEvent) => {
      if (nomeando !== null) return;
      const passoFoco = (p: number) =>
        setFoco((f) => ORDEM_FOCO[(ORDEM_FOCO.indexOf(f) + p + 3) % 3]);
      const passoAba = (p: number) =>
        setAba((a) => ABAS[(ABAS.indexOf(a) + p + ABAS.length) % ABAS.length]);
      if (e.key === "Tab") passoFoco(e.shiftKey ? -1 : 1);
      else if (e.key === "ArrowLeft") passoAba(-1);
      else if (e.key === "ArrowRight") passoAba(1);
      else if (e.key >= "1" && e.key <= "6") setAba(ABAS[Number(e.key) - 1]);
      else if (e.key === "ArrowUp" || e.key === "ArrowDown") {
        const passo = e.key === "ArrowUp" ? -1 : 1;
        if (foco === "ips") moverIp(passo);
        else if (foco === "mensagens") moverMensagem(passo);
        else return; // no detalhe, as setas rolam o conteúdo normalmente
      } else if (e.key === "Enter" && ipAtual !== null) {
        setNomearTambem(null);
        setNomeando(nomeDe(ipAtual) ?? "");
      } else if (e.key === "s" || e.key === "S") juntar(ipAtual && origens.get(ipAtual)?.parecido_com);
      else if (e.key === "d" || e.key === "D") dossie();
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", aoTeclar);
    return () => window.removeEventListener("keydown", aoTeclar);
  });

  return (
    <div
      className="tela-captura"
      style={{
        // minmax: com a janela estreita, as colunas cedem antes do detalhe.
        gridTemplateColumns: `minmax(${LIMITES.ips[0]}px, ${layout.ips}px) 8px minmax(${LIMITES.mensagens[0]}px, ${layout.mensagens}px) 8px minmax(${LIMITES.detalhe}px, 1fr)`,
        gridTemplateRows: `auto minmax(0, 1fr) 8px ${layout.graficos}px auto`,
      }}
    >
      <header className="cabecalho">
        <strong className="marca">Receptor</strong>
        <span className="apagado">v{versao}</span>
        <span>porta {info?.porta ?? "?"}</span>
        <span>{decorrido(segundos)}</span>
        <span className="valor">{total} msgs</span>
        <span className="valor">{ips.length} IPs</span>
        <span className="sucesso">{totalGrupos} grupos</span>
        <span className="alerta">{comAlerta} com alerta</span>
        <span className={capturando ? "rec" : "parado"}>{capturando ? "● REC" : "■ PARADO"}</span>
        <span className="espaco" />
        <button onClick={dossie}>Dossiê PDF</button>
        {capturando ? (
          <button className="perigo" onClick={parar}>Parar</button>
        ) : (
          <button className="primario" onClick={aoNovaCaptura}>Nova captura</button>
        )}
      </header>

      <section className={`painel coluna ${foco === "ips" ? "em-foco" : ""}`} onClick={() => setFoco("ips")}>
        <h3>IPs</h3>
        <ListaVirtual
          total={ips.length}
          selecionado={ipSel}
          emFoco={foco === "ips"}
          aoSelecionar={(i) => {
            setIpSel(i);
            setMsgSel(0);
          }}
          vazio={<p className="apagado">Aguardando mensagens...</p>}
          linha={(i) => {
            const g = grupos.get(ips[i])!;
            const o = origens.get(g.ip);
            const nome = nomeDe(g.ip);
            const alertas = g.mensagens.filter((m) => m.alertas.length > 0).length;
            return (
              <>
                <span>{g.ip}</span>
                {o?.hostname && <span className="valor"> {o.hostname}</span>}
                <span className="apagado"> ({g.mensagens.length}) {o?.por_minuto ?? 0}/min</span>
                {alertas > 0 && <span className="alerta"> !{alertas}</span>}
                {nome && <span className="sucesso"> ✓ {nome}</span>}
                {o?.parecido_com && (
                  <span className="acento" title="Parece o mesmo grupo: veja a aba Parecidos (6) ou tecle s">
                    {" "}≈ {o.parecido_com}
                  </span>
                )}
              </>
            );
          }}
        />
        {nomeando !== null && (
          <form
            className="nomear"
            onSubmit={(e) => {
              e.preventDefault();
              salvarNome();
            }}
          >
            <label>
              Nome de {ipAtual}
              {nomearTambem && ` e ${nomearTambem}`}
            </label>
            <input
              autoFocus
              value={nomeando}
              onChange={(e) => setNomeando(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Escape") {
                  setNomeando(null);
                  setNomearTambem(null);
                }
              }}
              placeholder="vazio remove o nome"
            />
          </form>
        )}
      </section>

      <Divisoria
        sentido="vertical"
        titulo="Largura da coluna de IPs"
        aoComecar={comecarArraste}
        aoArrastar={(d) =>
          mudarLayout((l) => ({ ...l, ips: limitar(partida.current.ips + d, LIMITES.ips) }))
        }
        aoRestaurar={() => mudarLayout((l) => ({ ...l, ips: LAYOUT_PADRAO.ips }))}
      />

      <section
        className={`painel coluna ${foco === "mensagens" ? "em-foco" : ""}`}
        onClick={() => setFoco("mensagens")}
      >
        <h3>
          Mensagens{ipAtual && ` · ${ipAtual} (${mensagens.length})`}
        </h3>
        <ListaVirtual
          quebrar
          chave={ipAtual}
          total={mensagens.length}
          selecionado={msgSel}
          emFoco={foco === "mensagens"}
          aoSelecionar={setMsgSel}
          linha={(i) => {
            const m = mensagens[i];
            return (
              <>
                <span className="apagado">{horaMs(m.ultimo)} </span>
                <span className="valor">x{m.vezes} </span>
                {m.alertas.length > 0 && <span className="alerta">! </span>}
                <span className={m.bruto ? "bruto" : ""}>{m.texto}</span>
              </>
            );
          }}
        />
      </section>

      <Divisoria
        sentido="vertical"
        titulo="Largura da coluna de mensagens"
        aoComecar={comecarArraste}
        aoArrastar={(d) =>
          mudarLayout((l) => ({
            ...l,
            mensagens: limitar(partida.current.mensagens + d, LIMITES.mensagens),
          }))
        }
        aoRestaurar={() => mudarLayout((l) => ({ ...l, mensagens: LAYOUT_PADRAO.mensagens }))}
      />

      <section
        className={`painel coluna detalhe ${foco === "detalhe" ? "em-foco" : ""}`}
        onClick={() => setFoco("detalhe")}
      >
        <h3>
          {aba === "Parecidos" && ipAtual
            ? `Parecidos · ${ipAtual}`
            : detalhe && ipAtual
              ? `Mensagem ${msgSel + 1}/${mensagens.length} · ${ipAtual}`
              : "Mensagem"}
        </h3>
        <Detalhe
          aba={aba}
          aoTrocarAba={setAba}
          detalhe={detalhe}
          parecidos={parecidos}
          aoJuntar={juntar}
        />
      </section>

      <Divisoria
        sentido="horizontal"
        titulo="Altura dos gráficos"
        aoComecar={comecarArraste}
        // Arrastar para cima aumenta os gráficos.
        aoArrastar={(d) =>
          mudarLayout((l) => ({
            ...l,
            graficos: limitar(partida.current.graficos - d, LIMITES.graficos),
          }))
        }
        aoRestaurar={() => mudarLayout((l) => ({ ...l, graficos: LAYOUT_PADRAO.graficos }))}
      />

      <div className="graficos">
        <Grafico
          titulo={`cpu ${(series.cpu.at(-1) ?? 0).toFixed(1)}%`}
          serie={series.cpu}
          cor="var(--acento)"
          rotulo={(v) => `${v.toFixed(0)}%`}
        />
        <Grafico
          titulo={
            memoriaJanela === null
              ? `memória ${(series.memoria.at(-1) ?? 0).toFixed(0)} MB`
              : `memória ${(series.memoria.at(-1) ?? 0).toFixed(0)} MB · janela ${humano(memoriaJanela)}`
          }
          dica={
            memoriaJanela === null
              ? "Só o processo do receptor. No macOS, a janela (WebKit) aparece à parte no Monitor de Atividade: \"tauri://localhost\" e \"Receptor Graphics and Media\"."
              : "Receptor (gráfico) e, ao lado, o WebView que desenha a janela. Mesmos números do monitor do sistema."
          }
          serie={series.memoria}
          cor="var(--secundaria)"
          rotulo={(v) => `${v.toFixed(0)} MB`}
        />
        <Grafico
          titulo={`rx ${series.mensagens.at(-1) ?? 0} msg/s · ${humano(ultimoBytes)}/s`}
          serie={series.mensagens}
          cor="var(--sucesso)"
          rotulo={(v) => v.toFixed(0)}
        />
        <section className="painel captura-info">
          <h3>captura</h3>
          <div className="campo"><span className="apagado">porta</span><span>{info?.porta ?? "?"}</span></div>
          <div className="campo"><span className="apagado">filtro</span><span>{info?.filtro ?? "todos"}</span></div>
          <div className="campo"><span className="apagado">csv</span><span title={info?.csv}>{info?.csv ?? "?"}</span></div>
          <div className="campo"><span className="apagado">grupos</span><span>{totalGrupos}</span></div>
        </section>
      </div>

      <footer className="rodape">
        {[
          ["Tab", "coluna"],
          ["↑↓", "navegar"],
          ["←→/1-6", "aba"],
          ["Enter", "nomear IP"],
          ["s", "juntar"],
          ["d", "dossiê"],
        ].map(([tecla, descricao]) => (
          <span key={tecla}>
            <kbd>{tecla}</kbd> {descricao}
          </span>
        ))}
        <span className="status apagado">│ {status}</span>
        <span className="espaco" />
        <span className="versao">v{versao}</span>
      </footer>
    </div>
  );
}
