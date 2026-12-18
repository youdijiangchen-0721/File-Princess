mod palette;
// Repack only complete, uncropped character poses, using one uniform scale.
// Each registration point is the horizontal centre and the shoe baseline.
use image::{
    RgbaImage,
    imageops::{FilterType, crop_imm, replace, resize},
};
fn pack() -> RgbaImage {
    let src = image::open("art-source/axe-sequence.png")
        .unwrap()
        .into_rgba8();
    assert_eq!(src.dimensions(), (1536, 1024));
    let mut out = RgbaImage::new(192 * 6, 192);
    let anchors = [
        (269, 448),
        (259, 450),
        (256, 455),
        (270, 487),
        (258, 487),
        (252, 488),
    ];
    for (i, (cx, floor)) in anchors.into_iter().enumerate() {
        let mut tile =
            crop_imm(&src, (i % 3) as u32 * 512, (i / 3) as u32 * 512, 512, 512).to_image();
        for c in tile.pixels_mut() {
            for j in 0..3 {
                c[j] = ((c[j] as u16 * c[3] as u16 + 127) / 255) as u8;
            }
        }
        let mut frame = resize(&tile, 184, 184, FilterType::Lanczos3);
        for c in frame.pixels_mut() {
            for j in 0..3 {
                c[j] = (c[j] as u16 * 255 / c[3].max(1) as u16).min(255) as u8;
            }
        }
        let x = 96 - (cx * 184 + 256) / 512;
        let y = 173 - (floor * 184 + 256) / 512;
        let mut cel = RgbaImage::new(192, 192);
        replace(&mut cel, &frame, x, y);
        replace(&mut out, &cel, 192 * i as i64, 0);
    }
    palette::grade(&mut out);
    out
}
fn main() {
    pack().save("assets/sprites/tuck.png").unwrap();
}

#[test]
fn shipped_pickup_matches_full_drawings() {
    let expected = pack();
    for file in ["src/builtin/sprites/tuck.png", "assets/sprites/tuck.png"] {
        let actual = image::open(file).unwrap().into_rgba8();
        assert!(
            actual == expected,
            "{file} no longer matches the six full-body cels"
        );
    }
}
