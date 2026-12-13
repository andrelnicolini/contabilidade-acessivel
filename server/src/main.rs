use axum::{Router, routing::get};
use tower_http::services::ServeDir;

async fn saude() -> String {
    format!("ok (v{})", env!("CARGO_PKG_VERSION"))
}

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/health", get(saude))
        .fallback_service(ServeDir::new("app/web"));
    // 0.0.0.0 para o celular alcançar o PC pela rede local/Tailscale
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000")
        .await
        .expect("porta 3000 ocupada");
    eprintln!("servidor em http://0.0.0.0:3000");
    axum::serve(listener, app).await.expect("servidor caiu");
}
