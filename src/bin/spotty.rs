#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    spotty_tui::run().await
}
