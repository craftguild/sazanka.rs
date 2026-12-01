use super::{Failure, MAX_PIXELS, Result, SIDE};
use fast_image_resize::{
    FilterType, IntoImageView, ResizeAlg, ResizeOptions, Resizer, images::Image,
};
use image::{
    DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageFormat, ImageReader,
    RgbImage, codecs::png,
};
use std::io::Cursor;

fn invalid(error: image::ImageError) -> Failure {
    match error {
        image::ImageError::Limits(_) => Failure::Large,
        _ => Failure::Invalid,
    }
}

fn encode(bytes: &[u8], width: u32, height: u32, color: ExtendedColorType) -> Result<Vec<u8>> {
    let mut output = Vec::new();
    png::PngEncoder::new_with_quality(
        &mut output,
        png::CompressionType::Fast,
        png::FilterType::Adaptive,
    )
    .write_image(bytes, width, height, color)
    .map_err(|_| Failure::Invalid)?;
    Ok(output)
}

pub fn image(input: &[u8]) -> Result<Vec<u8>> {
    let mut reader = ImageReader::new(Cursor::new(input))
        .with_guessed_format()
        .map_err(|_| Failure::Invalid)?;
    let format = reader.format().ok_or(Failure::Unsupported)?;
    if !matches!(
        format,
        ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::Gif | ImageFormat::WebP
    ) {
        return Err(Failure::Unsupported);
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_PIXELS as u32);
    limits.max_image_height = Some(MAX_PIXELS as u32);
    limits.max_alloc = Some(MAX_PIXELS * 8);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(invalid)?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(Failure::Large);
    }
    let orientation = decoder.orientation().map_err(|_| Failure::Invalid)?;
    let mut image = if format == ImageFormat::Jpeg {
        let mut scaled = jpeg_decoder::Decoder::new(Cursor::new(input));
        scaled.read_info().map_err(|_| Failure::Invalid)?;
        if scaled
            .info()
            .is_some_and(|info| info.pixel_format == jpeg_decoder::PixelFormat::RGB24)
        {
            scaled
                .scale(SIDE as u16, SIDE as u16)
                .map_err(|_| Failure::Invalid)?;
            let pixels = scaled.decode().map_err(|_| Failure::Invalid)?;
            let info = scaled.info().ok_or(Failure::Invalid)?;
            DynamicImage::ImageRgb8(
                RgbImage::from_raw(u32::from(info.width), u32::from(info.height), pixels)
                    .ok_or(Failure::Invalid)?,
            )
        } else {
            DynamicImage::from_decoder(decoder).map_err(|_| Failure::Invalid)?
        }
    } else {
        DynamicImage::from_decoder(decoder).map_err(|_| Failure::Invalid)?
    };
    image.apply_orientation(orientation);
    let scale = (f64::from(SIDE) / f64::from(image.width().max(image.height()))).min(1.0);
    let width = (f64::from(image.width()) * scale).round().max(1.0) as u32;
    let height = (f64::from(image.height()) * scale).round().max(1.0) as u32;
    let mut output = Image::new(
        width,
        height,
        image.pixel_type().ok_or(Failure::Unsupported)?,
    );
    let options = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Bilinear));
    Resizer::new()
        .resize(&image, &mut output, &options)
        .map_err(|_| Failure::Invalid)?;
    encode(output.buffer(), width, height, image.color().into())
}

pub fn pdf(input: Vec<u8>) -> Result<Vec<u8>> {
    let pdf = hayro::hayro_syntax::Pdf::new(input).map_err(|_| Failure::Invalid)?;
    let page = pdf.pages().first().ok_or(Failure::Invalid)?;
    let (width, height) = page.render_dimensions();
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return Err(Failure::Invalid);
    }
    let scale = (SIDE as f32 / width.max(height)).min(1.0);
    if width * scale < 1.0 || height * scale < 1.0 {
        return Err(Failure::Invalid);
    }
    let pixmap = hayro::render(
        page,
        &hayro::RenderCache::new(),
        &Default::default(),
        &Default::default(),
        &hayro::PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: hayro::vello_cpu::color::palette::css::WHITE,
        },
    );
    encode(
        pixmap.data_as_u8_slice(),
        u32::from(pixmap.width()),
        u32::from(pixmap.height()),
        ExtendedColorType::Rgba8,
    )
}
