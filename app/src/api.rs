//! Única porta para o servidor. Erros viram a faixa vermelha da tela; a continuação só roda no sucesso.

use std::cell::Cell;

use ehttp::{Headers, Method, Request};
use serde_json::Value;

// No navegador o site é servido pelo próprio servidor: caminho relativo basta.
#[cfg(target_family = "wasm")]
fn base() -> String {
    String::new()
}

/// O endereço digitado no login; sem ele, o do build (`API_URL`) ou o próprio PC.
#[cfg(not(target_family = "wasm"))]
fn base() -> String {
    crate::local(|l| l.sessao["servidor"].as_str().map(String::from)).unwrap_or_else(|| PADRAO.to_string())
}

#[cfg(not(target_family = "wasm"))]
pub const PADRAO: &str = match option_env!("API_URL") {
    Some(u) => u,
    None => "http://127.0.0.1:3000",
};

thread_local! {
    static PENDENTES: Cell<u32> = const { Cell::new(0) };
}

pub fn get(caminho: &str, continuar: impl FnOnce(Value) + Send + 'static) {
    chamar(Method::GET, caminho, None, continuar);
}

pub fn post(caminho: &str, corpo: Value, continuar: impl FnOnce(Value) + Send + 'static) {
    chamar(Method::POST, caminho, Some(corpo), continuar);
}

pub fn patch(caminho: &str, corpo: Value, continuar: impl FnOnce(Value) + Send + 'static) {
    chamar(Method::PATCH, caminho, Some(corpo), continuar);
}

pub fn delete(caminho: &str) {
    chamar(Method::DELETE, caminho, None, |_| {});
}

/// Chamado na thread da interface. A resposta volta para ela via `invoke_from_event_loop`.
fn chamar(metodo: Method, caminho: &str, corpo: Option<Value>, continuar: impl FnOnce(Value) + Send + 'static) {
    let mut req = Request::get(format!("{}{caminho}", base()));
    req.method = metodo;
    req.headers = Headers::new(&[("Accept", "application/json"), ("Content-Type", "application/json")]);
    let token = crate::token();
    let com_sessao = token.is_some();
    if let Some(token) = token {
        req.headers.insert("Authorization", format!("Bearer {token}"));
    }
    req.body = corpo.map(|c| c.to_string().into_bytes()).unwrap_or_default();
    mudar_pendentes(1);
    ehttp::fetch(req, move |r| {
        let resultado = match r {
            Err(_) => Err((0, "Sem conexão com o servidor. Ele está ligado?".to_string())),
            Ok(resp) => {
                let json: Value = resp.text().and_then(|t| serde_json::from_str(t).ok()).unwrap_or(Value::Null);
                if resp.ok {
                    Ok(json)
                } else {
                    let msg = json["erro"].as_str().map(String::from);
                    Err((resp.status, msg.unwrap_or_else(|| format!("O servidor respondeu com erro {}", resp.status))))
                }
            }
        };
        let _ = slint::invoke_from_event_loop(move || {
            mudar_pendentes(-1);
            match resultado {
                Ok(json) => continuar(json),
                Err((401, _)) => crate::sem_sessao(com_sessao),
                Err((_, msg)) => crate::mostrar_erro(&msg),
            }
        });
    });
}

fn mudar_pendentes(delta: i32) {
    let n = PENDENTES.with(|p| {
        let n = p.get().saturating_add_signed(delta);
        p.set(n);
        n
    });
    crate::ocupado(n > 0);
}
