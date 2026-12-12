//! Pastel/Playful: large rounded nodes with an icon per type, animated flowing edges, soft shadows.
use super::Variant;
use leptos::prelude::*;
use sgui_core::Edge;
use sgui_web::{
    ctx::{Ctx2d, Labels, Painter, Sim, Style},
    shell::default_shell,
};
use wasm_bindgen::JsValue;

pub fn variant() -> Variant {
    Variant { id: "v08", name: "Pastel", view }
}

const CSS: &str = r#"
.v08 { --bg:#fff7fb; --panel:#ffffffcc; --fg:#4a3b5c; --muted:#8a7a9c; --border:#ecd9f2; --accent:#d35fa8; }
:root[data-theme="dark"] .v08 { --bg:#1d1a2b; --panel:#272337cc; --fg:#f0e6ff; --muted:#a999c4; --border:#3d3556; --accent:#ff9ad5; }
.v08 .stage { background: radial-gradient(circle at 20% 15%, #ffe3f1 0, transparent 45%), radial-gradient(circle at 85% 85%, #dcecff 0, transparent 45%), var(--bg); }
:root[data-theme="dark"] .v08 .stage { background: radial-gradient(circle at 20% 15%, #3a2450 0, transparent 45%), radial-gradient(circle at 85% 85%, #1f3552 0, transparent 45%), var(--bg); }
.v08 .side { background: var(--panel); backdrop-filter: blur(6px); }
.v08 details { border-radius: 14px; box-shadow: 0 2px 10px #c9a5d822; padding: 6px 12px; }
.v08 input, .v08 select, .v08 textarea, .v08 button { border-radius: 10px; }
.v08 button { background: color-mix(in srgb, var(--accent) 14%, var(--bg)); }
.v08 summary { color: var(--accent); }
"#;

fn icon(ty: &str) -> &'static str {
    match ty {
        "feature" => "🧩",
        "layer" => "🧱",
        "behavior" => "⚡",
        "decision" => "⚖️",
        "domain" => "🌐",
        "policy" => "🛡️",
        "foundation" => "🏛️",
        "design_token" => "🎨",
        "api_contract" => "📜",
        _ => {
            const FALLBACK: [&str; 8] = ["⭐", "🍀", "🔮", "🎈", "🍩", "🌈", "🦄", "🧸"];
            FALLBACK[ty.bytes().fold(7usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)) % 8]
        }
    }
}

/// Mix `#rrggbb` with white (light) or a deep violet (dark) to get a pastel fill.
fn pastel(hex: &str, dark: bool) -> String {
    let ch = |i: usize| u8::from_str_radix(hex.get(1 + 2 * i..3 + 2 * i).unwrap_or("80"), 16).unwrap_or(128) as f64;
    let (base, t) = if dark { ([46.0, 38.0, 70.0], 0.55) } else { ([255.0; 3], 0.62) };
    let m = |i: usize| (ch(i) * (1.0 - t) + base[i] * t).round() as u8;
    format!("rgb({},{},{})", m(0), m(1), m(2))
}

fn rounded_rect(c: &Ctx2d, x: f64, y: f64, w: f64, h: f64, r: f64) {
    c.begin_path();
    c.move_to(x + r, y);
    let _ = c.arc_to(x + w, y, x + w, y + h, r);
    let _ = c.arc_to(x + w, y + h, x, y + h, r);
    let _ = c.arc_to(x, y + h, x, y, r);
    let _ = c.arc_to(x, y, x + w, y, r);
    c.close_path();
}

fn edge(s: &Sim, c: &Ctx2d, e: &Edge, a: (f64, f64), b: (f64, f64), hi: bool) {
    let many = s.graph.edges.len() > 1500;
    let t = web_sys::js_sys::Date::now() / 1000.0;
    c.save();
    c.set_stroke_style_str(match (s.dark, hi) {
        (false, false) => "#d9b8e6",
        (false, true) => "#e0559f",
        (true, false) => "#5b4a7a",
        (true, true) => "#ff9ad5",
    });
    c.set_line_cap("round");
    if many && !hi {
        c.set_global_alpha(0.45);
    }
    c.set_line_width(if hi { 3.0 } else { 1.6 });
    if hi || !many {
        let d = web_sys::js_sys::Array::of2(&JsValue::from_f64(5.0), &JsValue::from_f64(9.0));
        let _ = c.set_line_dash(&d);
        c.set_line_dash_offset(-t * 28.0); // marching toward the target
    }
    c.begin_path();
    c.move_to(a.0, a.1);
    let (mx, my) = ((a.0 + b.0) / 2.0 - (b.1 - a.1) * 0.15, (a.1 + b.1) / 2.0 + (b.0 - a.0) * 0.15);
    c.quadratic_curve_to(mx, my, b.0, b.1);
    c.stroke();
    // round dot arrowhead just outside the target node
    let ang = (b.1 - my).atan2(b.0 - mx);
    let rb = s.radius(e.to) * s.view.k * 1.15;
    c.set_fill_style_str(if hi {
        "#e0559f"
    } else if s.dark {
        "#8a73b0"
    } else {
        "#c79ddb"
    });
    c.begin_path();
    let _ = c.arc(
        b.0 - rb * ang.cos(),
        b.1 - rb * ang.sin(),
        if hi { 4.0 } else { 3.0 },
        0.0,
        std::f64::consts::TAU,
    );
    c.fill();
    c.restore();
}

fn node(s: &Sim, c: &Ctx2d, i: usize, x: f64, y: f64, r: f64, active: bool) {
    let n = &s.graph.nodes[i];
    let st = s.mapping.style(&n.ty);
    c.save();
    if active || s.graph.nodes.len() <= 500 {
        c.set_shadow_color(if s.dark { "rgba(0,0,0,0.5)" } else { "rgba(150,100,170,0.28)" });
        c.set_shadow_blur(if active { 16.0 } else { 9.0 });
        c.set_shadow_offset_y(3.0);
    }
    rounded_rect(c, x - r, y - r, 2.0 * r, 2.0 * r, r * 0.45);
    c.set_fill_style_str(&pastel(&st.color, s.dark));
    c.fill();
    c.set_shadow_color("transparent");
    let ring = if active && s.dark {
        "#ffffff"
    } else if active {
        "#e0559f"
    } else {
        &st.color
    };
    c.set_stroke_style_str(ring);
    c.set_global_alpha(if active { 1.0 } else { 0.55 });
    c.set_line_width(if active { 3.0 } else { 1.5 });
    c.stroke();
    c.set_global_alpha(1.0);
    if r > 5.0 {
        c.set_text_align("center");
        c.set_text_baseline("middle");
        c.set_font(&format!("{}px system-ui, sans-serif", (r * 1.1).round()));
        let _ = c.fill_text(icon(&n.ty), x, y + r * 0.06);
    }
    c.restore();
}

fn view() -> AnyView {
    let style = Style {
        labels: Labels::Always,
        curved: true,
        node_scale: 1.3,
        painter: Painter {
            edge: Some(edge),
            node: Some(node),
            label_font: Some("600 11px ui-rounded, system-ui, sans-serif"),
            animate: true,
            ..Painter::default()
        },
        ..Style::default()
    };
    view! {
        <style>{CSS}</style>
        <div class="v08" style="display:contents">{default_shell(style)}</div>
    }
    .into_any()
}
