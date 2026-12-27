use crate::id;
use hayro_syntax::object::Stream;
use hayro_syntax::object::stream::ImageDecodeParams;
use hayro_syntax::{LoadSettings, Pdf};
use hayro_test_support::PdfBuilder;

fn open(builder: &PdfBuilder, settings: LoadSettings) -> Option<Pdf> {
    Pdf::new_with_settings(builder.build(), "", settings).ok()
}

fn max_decoded(len: usize) -> LoadSettings {
    LoadSettings::new().with_max_decoded_len(Some(len))
}

fn max_retained(len: usize) -> LoadSettings {
    LoadSettings::new().with_max_retained_len(Some(len))
}

fn compressed_catalog(number: u32, len: usize, with_type: bool) -> PdfBuilder {
    let catalog = "<< /Type /Catalog /Pages 2 0 R >>";
    let body = format!("1 0 {catalog}{}", " ".repeat(len));
    let first = "1 0 ".len();
    let data = miniz_oxide::deflate::compress_to_vec_zlib(body.as_bytes(), 6);
    let kind = if with_type { "/Type /ObjStm" } else { "" };

    PdfBuilder::new()
        .object_stream(number, &[(1, catalog)])
        .stream(
            number,
            &format!("{kind} /N 1 /First {first} /Filter /FlateDecode"),
            data,
        )
}

#[test]
fn stream_limit() {
    let builder = PdfBuilder::new().stream(4, "", [0; 100]);
    let decoded = |len| {
        let pdf = open(&builder, max_decoded(len)).unwrap();
        pdf.xref()
            .get::<Stream<'_>>(id(4))
            .unwrap()
            .decoded()
            .is_ok()
    };

    assert!(decoded(100));
    assert!(!decoded(99));
}

#[test]
fn declared_image_size_limit() {
    let builder = PdfBuilder::new().stream(4, "/Width 1000 /Height 1000", [0; 10]);
    let params = ImageDecodeParams {
        width: 1000,
        height: 1000,
        ..Default::default()
    };
    let decoded = |len| {
        let pdf = open(&builder, max_decoded(len)).unwrap();
        let stream = pdf.xref().get::<Stream<'_>>(id(4)).unwrap();
        stream.decoded_image(&params).is_ok()
    };

    assert!(decoded(1_000_000));
    assert!(!decoded(999_999));
}

#[test]
fn downscaled_image_limit() {
    let jpeg = include_bytes!("assets/rgb_16x16.jpg");
    let builder = PdfBuilder::new().stream(4, "/Filter /DCTDecode", jpeg);
    let params = ImageDecodeParams {
        width: 16,
        height: 16,
        num_components: Some(3),
        target_dimension: Some((8, 8)),
        ..Default::default()
    };
    let pdf = open(&builder, max_decoded(500)).unwrap();
    let stream = pdf.xref().get::<Stream<'_>>(id(4)).unwrap();

    assert_eq!(stream.decoded_image(&params).unwrap().data.len(), 192);
}

#[test]
fn object_stream_limit() {
    let builder = compressed_catalog(10, 100_000, true);

    assert!(open(&builder, max_decoded(200_000)).is_some());
    assert!(open(&builder, max_decoded(100_000)).is_none());
}

#[test]
fn xref_stream_limit() {
    // Without a type, the object stream can only be found through the xref stream.
    let builder = compressed_catalog(1_000, 0, false);

    assert!(open(&builder, max_decoded(100_000)).is_some());
    assert!(open(&builder, max_decoded(1_000)).is_none());
}

#[test]
fn retained_limit() {
    let builder = compressed_catalog(10, 100_000, true);

    assert!(open(&builder, max_retained(200_000)).is_some());
    assert!(open(&builder, max_retained(100_000)).is_none());
}

#[test]
fn page_content_limit() {
    let refs = "5 0 R ".repeat(20);
    let builder = PdfBuilder::new()
        .page(&format!("/MediaBox [0 0 100 100] /Contents [{refs}]"))
        .stream(5, "", [b' '; 100]);
    let content = |settings| {
        !open(&builder, settings).unwrap().pages()[0]
            .content()
            .is_empty()
    };

    assert!(content(max_decoded(10_000)));
    assert!(!content(max_decoded(1_000)));
}

#[test]
fn page_content_is_not_retained() {
    let count = 100;
    let kids: String = (0..count).map(|i| format!("{} 0 R ", 10 + i)).collect();
    let builder = (0..count).fold(
        PdfBuilder::new().object(
            2,
            format!("<< /Type /Pages /Kids [{kids}] /Count {count} >>"),
        ),
        |builder, i| {
            builder
                .object(
                    10 + i,
                    format!(
                        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 1 1] /Contents {} 0 R >>",
                        1000 + i
                    ),
                )
                .stream(1000 + i, "", [b' '; 1000])
        },
    );
    let pdf = open(&builder, max_retained(10_000)).unwrap();

    assert!(pdf.pages().iter().all(|page| page.content().len() == 1000));
}
