//! Sessão lembrada no aparelho: `{token, entidade, entidade_nome}` em JSON.
//! O token vale 30 dias no servidor; perdê-lo só obriga a entrar de novo.

use serde_json::Value;

#[cfg(not(target_family = "wasm"))]
mod guarda {
    use std::path::PathBuf;
    use std::sync::OnceLock;

    static PASTA: OnceLock<PathBuf> = OnceLock::new();

    /// No Android a pasta vem do sistema (`internal_data_path`); no PC, da pasta de configuração do usuário.
    #[allow(dead_code)]
    pub fn definir_pasta(pasta: PathBuf) {
        let _ = PASTA.set(pasta);
    }

    fn arquivo() -> Option<PathBuf> {
        let pasta = PASTA.get().cloned().or_else(|| {
            std::env::var_os("APPDATA")
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
                .map(|p| p.join("contabilidade-acessivel"))
        })?;
        Some(pasta.join("sessao.json"))
    }

    pub fn ler() -> Option<String> {
        std::fs::read_to_string(arquivo()?).ok()
    }

    pub fn gravar(texto: &str) {
        if let Some(a) = arquivo() {
            let _ = a.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(a, texto);
        }
    }

    pub fn apagar() {
        if let Some(a) = arquivo() {
            let _ = std::fs::remove_file(a);
        }
    }
}

#[cfg(target_family = "wasm")]
mod guarda {
    fn armazenamento() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }

    pub fn ler() -> Option<String> {
        armazenamento()?.get_item("sessao").ok()?
    }

    pub fn gravar(texto: &str) {
        if let Some(a) = armazenamento() {
            let _ = a.set_item("sessao", texto);
        }
    }

    pub fn apagar() {
        if let Some(a) = armazenamento() {
            let _ = a.remove_item("sessao");
        }
    }
}

#[cfg(target_os = "android")]
pub use guarda::definir_pasta;

pub fn ler() -> Value {
    guarda::ler().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
}

pub fn gravar(sessao: &Value) {
    guarda::gravar(&sessao.to_string());
}

pub fn apagar() {
    guarda::apagar();
}
