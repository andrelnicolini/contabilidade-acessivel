//! No PC, o app liga o servidor sozinho: quem instala não precisa abrir terminal.
//! Só quando o endereço é este PC e nada responde nessa porta (em desenvolvimento, `cargo run -p server` continua valendo).

use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Porta local do endereço, se ele aponta para este PC.
fn porta_local(endereco: &str) -> Option<u16> {
    let sem_esquema = endereco.split_once("://").map_or(endereco, |(_, r)| r);
    let (host, porta) = sem_esquema.trim_end_matches('/').rsplit_once(':')?;
    matches!(host, "127.0.0.1" | "localhost").then_some(())?;
    porta.parse().ok()
}

fn responde(porta: u16) -> bool {
    let alvo = SocketAddr::from(([127, 0, 0, 1], porta));
    TcpStream::connect_timeout(&alvo, Duration::from_millis(300)).is_ok()
}

/// Versão web: a do repositório em desenvolvimento; instalado, a pasta `web` ao lado do executável.
fn pasta_web() -> PathBuf {
    let repositorio = PathBuf::from("app/web");
    if repositorio.is_dir() {
        return repositorio;
    }
    std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("web"))).unwrap_or(repositorio)
}

/// Sobe o servidor numa thread e espera a porta abrir (até 5 s), para a 1ª chamada não falhar.
pub fn iniciar_se_preciso(endereco: &str) {
    let Some(porta) = porta_local(endereco) else { return };
    if responde(porta) {
        return;
    }
    let Some(pasta) = crate::sessao::pasta() else { return };
    let _ = std::fs::create_dir_all(&pasta);
    // shortcut: caminho dentro de URL; um "?" ou "#" no nome da pasta do usuário quebraria, trocar por SqliteConnectOptions::filename se acontecer
    let banco = format!("sqlite://{}", pasta.join("contas.db").to_string_lossy().replace('\\', "/"));
    let servidor = std::thread::spawn(move || {
        let erro = match tokio::runtime::Runtime::new() {
            Ok(rt) => rt.block_on(server::servir(&banco, &pasta_web(), &format!("0.0.0.0:{porta}"))).err(),
            Err(e) => Some(e),
        };
        if let Some(e) = erro {
            let msg = format!("Não consegui ligar o servidor deste PC: {e}");
            let _ = slint::invoke_from_event_loop(move || crate::mostrar_erro(&msg));
        }
    });
    let limite = Instant::now() + Duration::from_secs(5);
    while Instant::now() < limite && !servidor.is_finished() && !responde(porta) {
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_liga_para_este_pc() {
        assert_eq!(porta_local("http://127.0.0.1:3000"), Some(3000));
        assert_eq!(porta_local("http://localhost:8080/"), Some(8080));
        assert_eq!(porta_local("http://192.168.0.10:3000"), None);
        assert_eq!(porta_local("http://pc.tail1234.ts.net:3000"), None);
    }
}
