use crate::config::ThemeConfig;

/// Generates GTK4 CSS for the popup window and container based on `ThemeConfig`.
pub fn generate_popup_css(theme: &ThemeConfig) -> String {
    let win_radius = if theme.rounded { theme.window_radius } else { 0 };
    let btn_radius = if theme.rounded { theme.border_radius } else { 0 };
    let bg_rgba = hex_to_rgba(&theme.background, theme.background_opacity);
    let alt_bg_rgba = hex_to_rgba(&theme.alt_background, theme.background_opacity);
    let shift_bg_rgba = hex_to_rgba(&theme.shift_background, theme.background_opacity);
    let win_opacity = theme.window_opacity.clamp(0.0, 1.0);
    let border_css = if theme.border_enabled && theme.border_width > 0 {
        format!("border: {}px solid {};", theme.border_width, theme.border_color)
    } else {
        "border: none;".to_string()
    };
    let win_border_css = if theme.window_border_width > 0 {
        format!(
            "border: {}px solid {};",
            theme.window_border_width, theme.window_border_color
        )
    } else {
        "border: none;".to_string()
    };
    let btn_padding = theme.button_padding;
    let title_size = theme.title_font_size.max(6);
    let desc_size = theme.description_font_size.max(6);
    let header_css = if theme.header_background_enabled {
        let header_bg = hex_to_rgba(&theme.header_background, theme.header_background_opacity);
        format!(
            ".chordway-header {{\n    background-color: {header_bg};\n    border-radius: {}px;\n    padding: 10px 14px;\n    margin-bottom: 10px;\n}}\n\n.chordway-subtitle {{\n    font-size: {desc_size}px;\n    font-weight: 600;\n    color: {};\n    opacity: 0.92;\n    margin-bottom: 0;\n}}",
            theme.header_radius, theme.text_color
        )
    } else {
        format!(
            ".chordway-header {{\n    background-color: transparent;\n}}\n\n.chordway-subtitle {{\n    font-size: {desc_size}px;\n    font-weight: 600;\n    color: {};\n    opacity: 0.92;\n    margin-bottom: 10px;\n}}",
            theme.text_color
        )
    };
    let font_css = match theme.font_family.as_deref().map(str::trim) {
        Some(font) if !font.is_empty() => {
            let escaped = font.replace('\\', "\\\\").replace('"', "\\\"");
            format!(
                ".chordway-container,\n.chordway-container * {{\n    font-family: \"{escaped}\", sans-serif;\n}}\n"
            )
        }
        _ => String::new(),
    };

    format!(
        r#"
window.chordway-window {{
    background-color: transparent;
}}

.chordway-container {{
    background-color: {bg};
    color: {fg};
    opacity: {win_opacity:.2};
    border-radius: {win_radius}px;
    padding: 20px 24px;
    {win_border_css}
}}

{font_css}

.chordway-container.mode-alt {{
    background-color: {alt_bg};
}}

.chordway-container.mode-shift {{
    background-color: {shift_bg};
}}

.chordway-title {{
    font-size: {title_size}px;
    font-weight: 800;
    color: {fg};
}}

{header_css}

.chordway-section-title {{
    font-size: 18px;
    font-weight: 800;
    color: {fg};
    margin-top: 6px;
    margin-bottom: 4px;
}}

.chordway-separator {{
    background-color: {fg};
    min-height: 2px;
    margin-top: 12px;
    margin-bottom: 8px;
}}

.chordway-hint {{
    font-size: 12px;
    font-weight: 600;
    color: {fg};
    opacity: 0.72;
    margin-top: 8px;
}}

button.chordway-btn {{
    background-image: none;
    background-color: {btn_bg};
    color: {btn_fg};
    border-radius: {btn_radius}px;
    {border_css}
    font-size: 16px;
    font-weight: 800;
    min-width: 108px;
    min-height: 44px;
    padding: {btn_padding}px;
    box-shadow: none;
}}

button.chordway-btn:hover {{
    opacity: 0.9;
}}

button.chordway-btn:active {{
    opacity: 0.8;
}}
"#,
        bg = bg_rgba,
        alt_bg = alt_bg_rgba,
        shift_bg = shift_bg_rgba,
        fg = theme.text_color,
        btn_bg = theme.button_background,
        btn_fg = theme.button_text_color,
        win_radius = win_radius,
        win_opacity = win_opacity,
        btn_radius = btn_radius,
        border_css = border_css,
        win_border_css = win_border_css,
        btn_padding = btn_padding,
        title_size = title_size,
        header_css = header_css,
        font_css = font_css,
    )
}

fn hex_to_rgba(hex: &str, alpha: f64) -> String {
    let h = hex.trim().trim_start_matches('#');
    if h.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        )
    {
        return format!("rgba({r}, {g}, {b}, {:.2})", alpha.clamp(0.0, 1.0));
    }
    hex.to_string()
}
