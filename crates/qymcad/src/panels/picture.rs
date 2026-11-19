//! THE TEXTURE OF A PICTURE GIVEN AS PNG BYTES: decoded once and kept in the toolkit's memory under its name, so a
//! window drawn every frame (an animation of the help redraws twice a second) does not decode its pictures again. The
//! memory lives exactly as long as the textures do.

/// The texture of the PNG `bytes` named `name`, made at the first asking and kept; none when the bytes do not read as
/// a picture.
pub(crate) fn png_texture(
    ctx: &egui::Context,
    name: &str,
    bytes: &[u8],
    options: egui::TextureOptions,
) -> Option<egui::TextureHandle> {
    let id = egui::Id::new("png-texture").with(name);
    if let Some(kept) = ctx.data(|data| data.get_temp::<egui::TextureHandle>(id)) {
        return Some(kept);
    }
    let picture = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [usize::try_from(picture.width()).ok()?, usize::try_from(picture.height()).ok()?];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, picture.as_raw());
    let texture = ctx.load_texture(name, image, options);
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    Some(texture)
}
