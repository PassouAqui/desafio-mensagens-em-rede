// Chamadas ao backend Rust e eventos que ele emite.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getVersion } from "@tauri-apps/api/app";

import type {
  ConfigCaptura,
  Detalhe,
  InfoCaptura,
  Lote,
  Recursos,
  Resumo,
} from "./tipos";

export const iniciarCaptura = (config: ConfigCaptura) =>
  invoke<InfoCaptura>("iniciar_captura", { config });

export const pararCaptura = () => invoke<void>("parar_captura");

/** Nome vazio remove a identificação; devolve o nome gravado. */
export const nomearIp = (ip: string, nome: string) =>
  invoke<string | null>("nomear_ip", { ip, nome });

/** Gera o dossiê em PDF e devolve o caminho absoluto. */
export const gerarDossie = () => invoke<string>("gerar_dossie");

export const detalhe = (ip: string, indice: number) =>
  invoke<Detalhe | null>("detalhe", { ip, indice });

export const resumo = () => invoke<Resumo>("resumo");

export const versao = () => getVersion();

export const aoReceberLote = (f: (lote: Lote) => void): Promise<UnlistenFn> =>
  listen<Lote>("mensagens", (e) => f(e.payload));

export const aoMedirRecursos = (f: (r: Recursos) => void): Promise<UnlistenFn> =>
  listen<Recursos>("recursos", (e) => f(e.payload));
