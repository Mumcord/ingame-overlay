//! What the game side draws: a finished image and where it goes on the screen.

/// Premultiplied RGBA pixels, row by row, `width * height * 4` bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width * height * 4` bytes, premultiplied alpha.
    pub pixels: Vec<u8>,
}

impl Image {
    /// A fully transparent image.
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; (width as usize) * (height as usize) * 4],
        }
    }

    /// Premultiplied pixel at (x, y). Panics outside the image.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y as usize) * (self.width as usize) + x as usize) * 4;
        [
            self.pixels[i],
            self.pixels[i + 1],
            self.pixels[i + 2],
            self.pixels[i + 3],
        ]
    }

    /// Whether `pixels` has exactly `width * height * 4` bytes and the image is not empty.
    pub fn is_valid(&self) -> bool {
        self.width > 0
            && self.height > 0
            && (self.width as usize)
                .checked_mul(self.height as usize)
                .and_then(|n| n.checked_mul(4))
                == Some(self.pixels.len())
    }
}

/// Screen corner the overlay sits in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Corner {
    /// Top left.
    #[default]
    TopLeft,
    /// Top right.
    TopRight,
    /// Bottom left.
    BottomLeft,
    /// Bottom right.
    BottomRight,
}

/// An image and its place on the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// The overlay itself.
    pub image: Image,
    /// The corner it sits in.
    pub corner: Corner,
    /// Distance from the screen edges in pixels.
    pub margin: u32,
}

/// Top-left position of a `size` overlay in `corner` of a `screen`, or `None` when it does not
/// fit (it is then not drawn). Tight screens shrink the margin first.
pub fn place(
    corner: Corner,
    margin: u32,
    size: (u32, u32),
    screen: (u32, u32),
) -> Option<(u32, u32)> {
    let free_x = screen.0.checked_sub(size.0)?;
    let free_y = screen.1.checked_sub(size.1)?;
    let left = margin.min(free_x);
    let top = margin.min(free_y);
    let right = free_x.saturating_sub(margin);
    let bottom = free_y.saturating_sub(margin);
    Some(match corner {
        Corner::TopLeft => (left, top),
        Corner::TopRight => (right, top),
        Corner::BottomLeft => (left, bottom),
        Corner::BottomRight => (right, bottom),
    })
}

/// Scale for a screen `height` pixels tall: 1 up to 1080p, then growing with the height. The
/// game side passes it to the renderer so overlays keep their size on large screens.
pub fn display_scale_for(height: u32) -> f32 {
    // Screen heights are far below f32 precision limits.
    #[allow(clippy::cast_precision_loss)]
    let scale = (height as f32 / 1080.0).max(1.0);
    scale
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlays_are_placed_in_corners_with_a_margin() {
        let screen = (1920, 1080);
        let size = (200, 100);
        assert_eq!(place(Corner::TopLeft, 16, size, screen), Some((16, 16)));
        assert_eq!(place(Corner::TopRight, 16, size, screen), Some((1704, 16)));
        assert_eq!(place(Corner::BottomLeft, 16, size, screen), Some((16, 964)));
        assert_eq!(
            place(Corner::BottomRight, 16, size, screen),
            Some((1704, 964))
        );
        // Tight screens shrink the margin; too small ones skip drawing.
        assert_eq!(
            place(Corner::BottomRight, 16, size, (210, 100)),
            Some((0, 0))
        );
        assert_eq!(place(Corner::TopLeft, 16, size, (100, 100)), None);
    }

    #[test]
    fn display_scale_grows_above_1080p() {
        assert!((display_scale_for(720) - 1.0).abs() < f32::EPSILON);
        assert!((display_scale_for(2160) - 2.0).abs() < f32::EPSILON);
    }

    #[test]
    fn images_check_their_pixel_buffer() {
        assert!(Image::new(2, 3).is_valid());
        assert!(!Image::new(0, 3).is_valid());
        let mut short = Image::new(2, 2);
        short.pixels.pop();
        assert!(!short.is_valid());
    }
}
