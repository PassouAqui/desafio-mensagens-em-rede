// Alterna entre a configuração e a captura.

import { useEffect, useState } from "react";

import * as api from "./api";
import { Captura } from "./Captura";
import { Config } from "./Config";
import type { InfoCaptura } from "./tipos";

type Tela = { nome: "config" } | { nome: "captura"; info: InfoCaptura | null };

export function App() {
  const [tela, setTela] = useState<Tela>({ nome: "config" });
  const [versao, setVersao] = useState("");

  useEffect(() => {
    api.versao().then(setVersao);
    // Se a janela recarregar no meio de uma captura, volta direto para ela.
    api.resumo().then((r) => r.capturando && setTela({ nome: "captura", info: r.info }));
  }, []);

  return tela.nome === "config" ? (
    <Config versao={versao} aoIniciar={(info) => setTela({ nome: "captura", info })} />
  ) : (
    <Captura info={tela.info} versao={versao} aoNovaCaptura={() => setTela({ nome: "config" })} />
  );
}
