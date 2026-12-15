//! An image the page shows: what it is drawn from, its pixels for copying,
//! and how large it is shown.

use super::clipboard::PastedImage;
use super::render;
use ::image::metadata::Orientation;
use ::image::{DynamicImage, ImageDecoder, ImageReader};
use iced::Size;
use iced::widget::{image, svg};
use resvg::tiny_skia;
use std::io::Cursor;
use std::path::PathBuf;

/// What an image is drawn from.
#[derive(Debug, Clone, PartialEq)]
pub enum Picture {
    Raster(image::Handle),
    Svg(svg::Handle),
}

/// Where the bytes of an image are.
#[derive(Debug, Clone, PartialEq)]
pub enum ImageData {
    File(PathBuf),
    /// From a `data:` URL.
    Bytes {
        bytes: Vec<u8>,
        svg: bool,
    },
}

/// How an image is shown beyond its own pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ImageLook {
    /// The `width` of its `<img>`, at the editor's zoom.
    pub width: Option<f32>,
    /// The `zoom` of its style.
    pub zoom: Option<f32>,
    pub border: bool,
}

impl ImageLook {
    /// The size of the picture (without its border) of an image of `natural`
    /// size where there is room for `limit`.
    pub fn size(&self, natural: Size, limit: f32) -> Size {
        let wanted = self.width.unwrap_or(natural.width) * self.zoom.unwrap_or(1.0);
        let width = wanted.min(limit - 2.0 * self.frame()).max(0.0);
        let height = if natural.width > 0.0 { natural.height * width / natural.width } else { 0.0 };
        Size::new(width, height)
    }

    /// The thickness of the frame on each side.
    pub fn frame(&self) -> f32 {
        if self.border { 1.0 } else { 0.0 }
    }
}

/// The largest side of a bitmap drawn from an SVG image.
const SVG_MAX: f32 = 16384.0;

enum Source {
    Raster(Vec<u8>),
    Svg(Vec<u8>),
}

fn source(data: &ImageData) -> Result<Source, String> {
    Ok(match data {
        ImageData::Bytes { bytes, svg: true } => Source::Svg(bytes.clone()),
        ImageData::Bytes { bytes, svg: false } => Source::Raster(bytes.clone()),
        ImageData::File(path) => {
            let bytes = std::fs::read(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
            if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) {
                Source::Svg(bytes)
            } else {
                Source::Raster(bytes)
            }
        }
    })
}

/// A decoder of a raster image, and how its pixels are turned to be shown.
fn decoder(bytes: &[u8]) -> Result<(impl ImageDecoder + '_, Orientation), String> {
    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?
        .into_decoder()
        .map_err(|e| format!("failed to read the image: {e}"))?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    Ok((decoder, orientation))
}

/// The image's size in its own pixels (an SVG image's declared size).
pub fn natural_size(data: &ImageData) -> Option<Size> {
    match source(data).ok()? {
        Source::Svg(bytes) => {
            let size = render::svg_tree(&bytes).ok()?.size();
            Some(Size::new(size.width(), size.height()))
        }
        Source::Raster(bytes) => {
            let (decoder, orientation) = decoder(&bytes).ok()?;
            let (width, height) = decoder.dimensions();
            let turned = matches!(
                orientation,
                Orientation::Rotate90
                    | Orientation::Rotate270
                    | Orientation::Rotate90FlipH
                    | Orientation::Rotate270FlipH
            );
            let (width, height) = if turned { (height, width) } else { (width, height) };
            Some(Size::new(width as f32, height as f32))
        }
    }
}

/// The image's pixels at its own size (the first frame of an animation).
pub fn bitmap(data: &ImageData) -> Result<PastedImage, String> {
    match source(data)? {
        Source::Svg(bytes) => {
            let tree = render::svg_tree(&bytes)?;
            let (width, height) = (tree.size().width().ceil(), tree.size().height().ceil());
            let pixmap = (width <= SVG_MAX && height <= SVG_MAX)
                .then(|| tiny_skia::Pixmap::new(width as u32, height as u32))
                .flatten();
            let mut pixmap = pixmap.ok_or("The image is too large to copy.")?;
            resvg::render(&tree, tiny_skia::Transform::identity(), &mut pixmap.as_mut());
            let rgba = pixmap
                .pixels()
                .iter()
                .flat_map(|p| {
                    let p = p.demultiply();
                    [p.red(), p.green(), p.blue(), p.alpha()]
                })
                .collect();
            Ok(PastedImage { width: pixmap.width(), height: pixmap.height(), rgba })
        }
        Source::Raster(bytes) => {
            let (decoder, orientation) = decoder(&bytes)?;
            let mut pixels =
                DynamicImage::from_decoder(decoder).map_err(|e| format!("failed to read the image: {e}"))?;
            pixels.apply_orientation(orientation);
            let pixels = pixels.into_rgba8();
            Ok(PastedImage { width: pixels.width(), height: pixels.height(), rgba: pixels.into_raw() })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &[u8] =
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="6" height="3"><rect width="6" height="3" fill="#ff0000"/></svg>"##;

    fn png(width: u32, height: u32) -> ImageData {
        let mut bytes = std::io::Cursor::new(Vec::new());
        ::image::RgbaImage::from_pixel(width, height, ::image::Rgba([9, 8, 7, 255]))
            .write_to(&mut bytes, ::image::ImageFormat::Png)
            .unwrap();
        ImageData::Bytes { bytes: bytes.into_inner(), svg: false }
    }

    #[test]
    fn an_image_is_shown_at_its_zoom_of_its_own_size_within_the_room() {
        let natural = Size::new(400.0, 200.0);
        let size = |width, zoom, limit| ImageLook { width, zoom, border: false }.size(natural, limit);
        assert_eq!(size(None, None, 800.0), natural);
        assert_eq!(size(None, Some(0.25), 800.0), Size::new(100.0, 50.0));
        assert_eq!(size(None, Some(1.5), 800.0), Size::new(600.0, 300.0));
        assert_eq!(size(None, Some(0.5), 100.0), Size::new(100.0, 50.0));
        assert_eq!(size(None, None, 100.0), Size::new(100.0, 50.0));
        assert_eq!(size(Some(100.0), None, 800.0), Size::new(100.0, 50.0));
        assert_eq!(size(Some(100.0), Some(2.0), 800.0), Size::new(200.0, 100.0));
        // The frame takes its room from the picture.
        let framed = ImageLook { border: true, ..ImageLook::default() };
        assert_eq!(framed.size(natural, 102.0), Size::new(100.0, 50.0));
    }

    #[test]
    fn the_pixels_are_the_images_own() {
        let data = png(5, 4);
        assert_eq!(natural_size(&data), Some(Size::new(5.0, 4.0)));
        let bitmap_ = bitmap(&data).unwrap();
        assert_eq!((bitmap_.width, bitmap_.height, &bitmap_.rgba[..4]), (5, 4, &[9, 8, 7, 255][..]));
        let data = ImageData::Bytes { bytes: SVG.to_vec(), svg: true };
        assert_eq!(natural_size(&data), Some(Size::new(6.0, 3.0)));
        let bitmap_ = bitmap(&data).unwrap();
        assert_eq!((bitmap_.width, bitmap_.height, &bitmap_.rgba[..4]), (6, 3, &[255, 0, 0, 255][..]));
    }

    #[test]
    fn a_broken_image_says_why() {
        let data = ImageData::Bytes { bytes: b"no image".to_vec(), svg: false };
        assert_eq!(natural_size(&data), None);
        assert!(bitmap(&data).is_err());
        assert!(bitmap(&ImageData::File("no such file.png".into())).is_err());
    }
}
