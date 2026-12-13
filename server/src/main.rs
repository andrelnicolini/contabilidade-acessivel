use tower_http::services::ServeDir;

#[tokio::main]
async fn main() {
    // relativo à pasta de onde o servidor é iniciado (a raiz do repositório)
    let url = std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite:contas.db".into());
    let db = server::conectar(&url).await.expect("não consegui abrir o banco de dados");
    let app = server::app(db).fallback_service(ServeDir::new("app/web"));
    // 0.0.0.0 para o celular alcançar o PC pela rede local/Tailscale
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000")
        .await
        .expect("porta 3000 ocupada");
    eprintln!("servidor em http://0.0.0.0:3000 (banco: {url})");
    axum::serve(listener, app).await.expect("servidor caiu");
}
