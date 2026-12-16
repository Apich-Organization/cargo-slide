//! RGBA image handle used by the slide cache and the GPUI image renderer.

use gpui::RenderImage;
use std::sync::Arc;
use std::sync::OnceLock;

struct ImageInner {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    render: OnceLock<Arc<RenderImage>>,
}

/// Cheaply cloneable raster image produced by `resvg`/`tiny-skia`.
#[derive(Clone)]
pub struct ImageHandle(Arc<ImageInner>);

impl std::fmt::Debug for ImageHandle {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("ImageHandle")
            .field("width", &self.0.width)
            .field("height", &self.0.height)
            .finish()
    }
}

impl ImageHandle {
    /// Construct from straight RGBA8 pixels.
    #[must_use]
    pub fn from_rgba(
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    ) -> Self {
        Self(Arc::new(ImageInner {
            width,
            height,
            rgba,
            render: OnceLock::new(),
        }))
    }

    #[must_use]
    pub fn width(&self) -> u32 {
        self.0.width
    }

    #[must_use]
    pub fn height(&self) -> u32 {
        self.0.height
    }

    /// Convert to a GPUI `RenderImage` (BGRA8 straight alpha, cached).
    #[must_use]
    pub fn to_render_image(&self) -> Arc<RenderImage> {
        self.0
            .render
            .get_or_init(|| {
                let (w, h) = (self.0.width.max(1), self.0.height.max(1));
                let src = &self.0.rgba;
                let mut bgra = vec![0u8; (w as usize).saturating_mul(h as usize).saturating_mul(4)];
                for (dst, px) in bgra.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                    let (r, g, b, a) = (px[0], px[1], px[2], px[3]);
                    // tiny-skia pixmaps are premultiplied; GPUI expects straight alpha.
                    if a > 0 && a < 255 {
                        let scale = 255.0 / f32::from(a);
                        dst[0] = ((f32::from(b) * scale).round() as u8).min(255);
                        dst[1] = ((f32::from(g) * scale).round() as u8).min(255);
                        dst[2] = ((f32::from(r) * scale).round() as u8).min(255);
                    } else {
                        dst[0] = b;
                        dst[1] = g;
                        dst[2] = r;
                    }
                    dst[3] = a;
                }
                let frame = image::Frame::new(
                    image::RgbaImage::from_raw(w, h, bgra)
                        .unwrap_or_else(|| image::RgbaImage::new(w, h)),
                );
                Arc::new(RenderImage::new(smallvec::smallvec![frame]))
            })
            .clone()
    }
}

impl PartialEq for ImageHandle {
    fn eq(
        &self,
        other: &Self,
    ) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
