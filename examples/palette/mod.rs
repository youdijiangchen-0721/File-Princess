use image::RgbaImage;
// Grade by pixel, never by frame statistics: unchanged pixels must not flicker.
pub fn grade(pic: &mut RgbaImage) {
    let sat = |x: f32| x.clamp(0., 1.);
    for c in pic.pixels_mut() {
        if c[3] == 0 {
            continue;
        }
        let [r, g, b, _] = c.0.map(f32::from);
        let y = 0.26 * r + 0.61 * g + 0.13 * b;
        let mut rgb = [r, g, b];
        let mut ramp = |stops: &[[f32; 4]], weight: f32| {
            if weight == 0. {
                return;
            }
            for pair in stops.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                if y >= a[0] && y < b[0] {
                    let f = (y - a[0]) / (b[0] - a[0]);
                    for i in 0..3 {
                        rgb[i] += weight * (a[i + 1] * (1. - f) + b[i + 1] * f - rgb[i]);
                    }
                    break;
                }
            }
        };
        let warm = sat((r - b - 8.) / 38.) * sat((g - b + 5.) / 24.) * sat((y - 60.) / 55.);
        let blush = sat((r - g - 6.) / 30.) * sat((b - g + 14.) / 16.) * sat((y - 115.) / 50.);
        let shade = sat((120. - y) / 50.)
            * sat((b - g + 10.) / 20.)
            * sat((95. - (r - g)) / 44.)
            * sat((65. - (b - r)) / 30.);
        ramp(
            &[
                [0., 16., 10., 24.],
                [48., 59., 39., 59.],
                [90., 113., 74., 99.],
                [130., 151., 104., 135.],
            ],
            0.64 * shade,
        );
        ramp(
            &[
                [50., 86., 36., 39.],
                [105., 164., 83., 61.],
                [154., 224., 128., 84.],
                [197., 255., 181., 128.],
                [226., 255., 219., 182.],
                [256., 255., 251., 243.],
            ],
            0.82 * warm,
        );
        ramp(
            &[
                [95., 157., 60., 79.],
                [155., 240., 123., 138.],
                [196., 255., 175., 168.],
                [223., 255., 211., 195.],
                [256., 255., 249., 244.],
            ],
            0.70 * blush,
        );
        for i in 0..3 {
            c[i] = rgb[i].round() as u8;
        }
    }
}
