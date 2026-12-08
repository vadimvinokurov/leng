//! Menu-bar (tray) icon asset: black+alpha template PNG.
//!
//! The glyph is antialiased (supersampled in `icons/tray-generate.py`), so
//! alpha may take any value; a template image is painted from alpha alone
//! and macOS recolors it.

pub fn tray_icon() -> tauri::image::Image<'static> {
    tauri::image::Image::from_bytes(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/icons/tray.png"
    )))
    .expect("decode icons/tray.png")
}

#[test]
fn tray_icon_is_44px_black_and_alpha_template() {
    let img = tray_icon();
    assert_eq!((img.width(), img.height()), (44, 44));
    let mut opaque = false;
    let mut transparent = false;
    let rgba = img.rgba();
    for px in rgba.chunks_exact(4) {
        if px[3] > 0 {
            // Every visible pixel is pure black: a template image is
            // painted from alpha alone, any colored residue would tint it.
            assert_eq!(&px[..3], &[0, 0, 0]);
            if px[3] == 255 {
                opaque = true;
            }
        } else {
            transparent = true;
        }
    }
    assert!(opaque && transparent);
}

#[test]
fn tray_icon_glyph_geometry_is_a_plain_l() {
    let img = tray_icon();
    let rgba = img.rgba();
    let a = |x: usize, y: usize| rgba[(y * 44 + x) * 4 + 3];
    // letter landmarks on the 44px canvas, from tray-generate.py:
    assert_eq!(a(15, 35), 255); // inside the stem
    assert_eq!(a(30, 35), 255); // inside the foot, right part
    assert_eq!(a(8, 20), 0); // left of the stem — no badge frame
    assert_eq!(a(30, 20), 0); // right of the stem, above the foot
    // rounded stroke ends (antialiased): well outside the cap circles
    // (cap centers (16.8, 11.6) and (33.2, 34.8), radius 4.4) it is empty
    assert_eq!(a(22, 7), 0); // upper-right of the stem top cap
    assert_eq!(a(38, 30), 0); // upper-right of the foot end cap
}
