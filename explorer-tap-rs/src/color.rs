//! ABGR and normalized color conversion matching ExplorerTAP 2026.4.
#![allow(dead_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub(crate) const fn from_abgr(value: u32) -> Self {
        let [r, g, b, a] = value.to_le_bytes();
        Self { r, g, b, a }
    }

    pub(crate) fn as_normalized_rgba(self) -> [f32; 4] {
        [
            f32::from(self.r) / 255.0,
            f32::from(self.g) / 255.0,
            f32::from(self.b) / 255.0,
            f32::from(self.a) / 255.0,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abgr_channel_order_matches_upstream() {
        assert_eq!(
            Color::from_abgr(0x4433_2211),
            Color {
                r: 0x11,
                g: 0x22,
                b: 0x33,
                a: 0x44
            }
        );
    }

    #[test]
    fn normalized_channels_preserve_transparency_and_primaries() {
        assert_eq!(
            Color::from_abgr(0xff00_00ff).as_normalized_rgba(),
            [1.0, 0.0, 0.0, 1.0]
        );
        assert_eq!(Color::from_abgr(0).as_normalized_rgba(), [0.0; 4]);
    }
}
