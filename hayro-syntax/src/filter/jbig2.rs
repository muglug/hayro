use crate::object::Dict;
use crate::object::Stream;
use crate::object::dict::keys::JBIG2_GLOBALS;
use crate::object::stream::{FilterResult, ImageColorSpace, ImageData, ImageDecodeParams};
use alloc::borrow::Cow;
use alloc::vec;

pub(crate) fn decode(
    data: &[u8],
    params: &Dict<'_>,
    image_params: &ImageDecodeParams,
    max_len: usize,
) -> Option<FilterResult<'static>> {
    let globals = params
        .get::<Stream<'_>>(JBIG2_GLOBALS)
        .and_then(|g| g.decoded_data().ok());

    let mut settings = hayro_jbig2::DecodeSettings::default();
    settings.memory_limit = settings.memory_limit.map(|limit| limit.min(max_len));
    let globals = globals
        .map(|globals| hayro_jbig2::Globals::new(&globals, &settings))
        .transpose()
        .ok()?;
    let page = hayro_jbig2::Page::new_embedded(data, globals.as_ref(), &settings).ok()?;

    if (page.width() as usize).checked_mul(page.height() as usize)? > max_len {
        return None;
    }

    let bitmap = page.decode().ok()?;

    // Expand to 8 bpc unless indexed, for easier RGBA8 conversion.
    let (decoded, bpc) = if image_params.is_indexed {
        let row_bytes = (bitmap.width() as usize).div_ceil(8);
        let mut packed = vec![0; row_bytes * bitmap.height() as usize];
        bitmap.store_packed_into(&mut packed, row_bytes).ok()?;

        (packed, 1)
    } else {
        (bitmap.data_u8().ok()?, 8)
    };

    Some(FilterResult {
        data: Cow::Owned(decoded),
        image_data: Some(ImageData {
            alpha: None,
            color_space: Some(ImageColorSpace::Gray),
            bits_per_component: bpc,
            width: bitmap.width(),
            height: bitmap.height(),
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::decode;
    use crate::object::Dict;
    use crate::object::stream::ImageDecodeParams;

    #[test]
    fn decode_too_long() {
        // The segments of a file with one empty page of 1024x1024, without the file header.
        let data = &include_bytes!("../../../hayro-jbig2/tests/streams/memory_page.jbig2")[13..];
        let params = ImageDecodeParams::default();

        assert!(decode(data, &Dict::default(), &params, 1024 * 1024 - 1).is_none());
        assert!(decode(data, &Dict::default(), &params, 1024 * 1024).is_some());
    }
}
