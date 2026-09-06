//! Regenerate the packaging icons from the same clock used by the window and tray.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all("packaging/icons")?;
    for size in [32, 128, 256, 512] {
        image::save_buffer(
            format!("packaging/icons/{size}.png"),
            &pomy::icon_rgba(size),
            size,
            size,
            image::ColorType::Rgba8,
        )?;
    }
    Ok(())
}
