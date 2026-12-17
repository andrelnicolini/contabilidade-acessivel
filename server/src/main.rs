use std::path::PathBuf;

#[tokio::main]
async fn main() {
    let url = std::env::var("DATABASE_URL").unwrap_or_else(|_| banco_padrao());
    let web = std::env::var_os("WEB_DIR").map(PathBuf::from).unwrap_or_else(pasta_web);
    // 0.0.0.0 para o celular alcançar o PC pela rede local/Tailscale
    eprintln!("servidor em http://0.0.0.0:3000 (banco: {url}, web: {})", web.display());
    if let Err(e) = server::servir(&url, &web, "0.0.0.0:3000").await {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

/// Rodando da raiz do repositório (tem `app/web`).
fn no_repositorio() -> bool {
    PathBuf::from("app/web").is_dir()
}

/// No repositório, `contas.db` da raiz; instalado, o mesmo banco que o app do PC usa (%APPDATA%).
fn banco_padrao() -> String {
    match std::env::var_os("APPDATA") {
        Some(pasta) if !no_repositorio() => {
            let pasta = PathBuf::from(pasta).join("contabilidade-acessivel");
            let _ = std::fs::create_dir_all(&pasta);
            // shortcut: caminho dentro de URL; "?" ou "#" no nome da pasta quebraria, igual ao app (servidor_local.rs)
            format!("sqlite://{}", pasta.join("contas.db").to_string_lossy().replace('\\', "/"))
        }
        _ => "sqlite:contas.db".into(),
    }
}

/// `app/web` no repositório; instalado, a pasta `web` ao lado do executável.
fn pasta_web() -> PathBuf {
    if no_repositorio() {
        return PathBuf::from("app/web");
    }
    std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("web"))).unwrap_or_else(|| "web".into())
}
