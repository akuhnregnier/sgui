mod api;
mod app;
mod ctx;
mod panels;
mod render;
mod shell;
mod variants;

fn main() {
    leptos::mount::mount_to_body(app::App);
}
