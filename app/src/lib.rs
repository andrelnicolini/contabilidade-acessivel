#[cfg(target_family = "wasm")]
use wasm_bindgen::prelude::*;

slint::slint! {
    #[edition = "1.19"]
    import { Button, VerticalBox } from "std-widgets.slint";
    export component Principal inherits Window {
        title: "Contas a pagar (teste)";
        in property <string> status: "Servidor: consultando…";
        callback testar();
        VerticalBox {
            Text { text: "Contas a pagar (teste)"; font-size: 20px; }
            Text { text: root.status; }
            Button { text: "Testar de novo"; clicked => { root.testar(); } }
        }
    }
}

// No navegador o site é servido pelo próprio servidor: caminho relativo basta.
#[cfg(target_family = "wasm")]
fn url_saude() -> String {
    "/health".into()
}

#[cfg(not(target_family = "wasm"))]
fn url_saude() -> String {
    format!("{}/health", option_env!("API_URL").unwrap_or("http://127.0.0.1:3000"))
}

fn consultar(tela: &Principal) {
    tela.set_status("Servidor: consultando…".into());
    let fraca = tela.as_weak();
    ehttp::fetch(ehttp::Request::get(url_saude()), move |r| {
        let texto = match r {
            Ok(resp) if resp.ok => format!("Servidor: {}", resp.text().unwrap_or("?")),
            Ok(resp) => format!("Servidor: erro HTTP {}", resp.status),
            Err(e) => format!("Servidor: sem conexão ({e})"),
        };
        // no nativo o callback roda em outra thread; volta para a da interface
        let _ = fraca.upgrade_in_event_loop(move |t| t.set_status(texto.into()));
    });
}

#[cfg_attr(target_family = "wasm", wasm_bindgen(start))]
pub fn run() {
    let tela = Principal::new().expect("falha ao criar a janela");
    let fraca = tela.as_weak();
    tela.on_testar(move || {
        if let Some(t) = fraca.upgrade() {
            consultar(&t);
        }
    });
    consultar(&tela);
    tela.run().expect("falha no loop da interface");
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    slint::android::init(app).expect("falha ao iniciar Slint no Android");
    run();
}
