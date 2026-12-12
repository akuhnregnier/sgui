//! Demo app: 10 UI variants, variant arrows and an example-graph picker over the `sgui-web` library.
mod app;
mod variants;

fn main() {
    leptos::mount::mount_to_body(app::App);
}
