// Tela de configuração: porta, arquivo de saída e filtro de IP.

import { useState, type FormEvent } from "react";

import { iniciarCaptura } from "./api";
import type { InfoCaptura } from "./tipos";

interface Props {
  versao: string;
  aoIniciar: (info: InfoCaptura) => void;
}

export function Config({ versao, aoIniciar }: Props) {
  const [porta, setPorta] = useState("80");
  const [saida, setSaida] = useState("mensagens_recebidas.csv");
  const [filtro, setFiltro] = useState("");
  const [erro, setErro] = useState("");
  const [iniciando, setIniciando] = useState(false);

  async function iniciar(e: FormEvent) {
    e.preventDefault();
    const numero = Number(porta);
    if (!Number.isInteger(numero) || numero < 1 || numero > 65535) {
      setErro("Porta inválida (use um número de 1 a 65535).");
      return;
    }
    setIniciando(true);
    setErro("");
    try {
      aoIniciar(await iniciarCaptura({ porta: numero, saida, filtro }));
    } catch (falha) {
      setErro(String(falha));
    } finally {
      setIniciando(false);
    }
  }

  return (
    <main className="tela-config">
      <form className="cartao" onSubmit={iniciar}>
        <header>
          <h1>
            Receptor <span className="versao">v{versao}</span>
          </h1>
          <p className="apagado">Desafio de mensagens em rede · captura UDP broadcast</p>
        </header>

        <label>
          Porta <span className="apagado">(atividade: 80)</span>
          <input value={porta} onChange={(e) => setPorta(e.target.value)} inputMode="numeric" autoFocus />
        </label>
        <label>
          Arquivo de saída (CSV)
          <span className="dica">Caminho relativo vai para Documentos/Receptor.</span>
          <input value={saida} onChange={(e) => setSaida(e.target.value)} />
        </label>
        <label>
          Filtro de IP <span className="apagado">(vazio = todos)</span>
          <input value={filtro} onChange={(e) => setFiltro(e.target.value)} placeholder="ex.: 192.168.0.5" />
        </label>

        {erro && <p className="erro">{erro}</p>}
        <button className="primario" type="submit" disabled={iniciando}>
          {iniciando ? "Iniciando..." : "Iniciar captura"}
        </button>
      </form>
    </main>
  );
}
