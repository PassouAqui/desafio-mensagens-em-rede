//! Interface gráfica (Tauri) do receptor. Toda a lógica vem do `receptor-core`;
//! aqui ficam só os comandos que a janela chama e os eventos que ela recebe.

// Sem janela de console extra no Windows na versão de release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod captura;

fn main() {
    tauri::Builder::default()
        .manage(captura::Estado::default())
        .invoke_handler(tauri::generate_handler![
            captura::iniciar_captura,
            captura::parar_captura,
            captura::nomear_ip,
            captura::juntar,
            captura::parecidos,
            captura::gerar_dossie,
            captura::detalhe,
            captura::resumo,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao abrir a janela do receptor");
}
