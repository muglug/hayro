use crate::trace;
use hayro_interpret::font::GlyphRun;
use hayro_interpret::hayro_syntax::{LoadSettings, Pdf};
use hayro_interpret::kurbo::Rect;
use hayro_interpret::{
    ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps, InterpreterCache,
    InterpreterSettings, Path, TransformExt, TransparencyGroup, interpret_page,
};
use hayro_test_support::PdfBuilder;

#[test]
fn unbalanced_state_operators() {
    let pdf = PdfBuilder::with_content("/X Do 0 0 m 1 1 l S", "/XObject << /X 5 0 R >>").stream(
        5,
        "/Subtype /Form /BBox [0 0 5 5] /Group << /S /Transparency >>",
        "Q Q 1 0 0 RG q 0 0 2 2 re W n",
    );

    assert_eq!(
        trace(pdf.build()),
        [
            "group",
            "clip M0,0 L5,0 L5,5 L0,5 Z",
            "clip M0,0 L2,0 L2,2 L0,2 Z",
            "pop clip",
            "pop clip",
            "pop group",
            "path #000000 M0,0 L1,1",
        ]
    );
}

#[test]
fn form_that_draws_itself() {
    let pdf = PdfBuilder::with_content("/X Do", "/XObject << /X 5 0 R >>").stream(
        5,
        "/Subtype /Form /BBox [0 0 5 5] /Resources << /XObject << /X 5 0 R >> >>",
        "/X Do /X Do",
    );

    trace(pdf.build());
}

#[test]
fn inline_image_limit() {
    struct Images(usize);

    impl<'a> Device<'a> for Images {
        fn draw_path(&mut self, _: &Path, _: DrawProps<'a>, _: &DrawMode) {}
        fn push_clip_path(&mut self, _: &ClipPath) {}
        fn push_transparency_group(&mut self, _: TransparencyGroup<'a>) {}
        fn draw_glyph_run(&mut self, _: &GlyphRun<'_, 'a>, _: DrawProps<'a>, _: &DrawMode) {}
        fn draw_image(&mut self, image: Image<'a, '_>, _: ImageDrawProps<'a>) {
            if let Image::Raster(image) = image {
                image.with_rgba(|_, _| self.0 += 1, None);
            }
        }
        fn pop_clip(&mut self) {}
        fn pop_transparency_group(&mut self) {}
    }

    // 10,000 zeros in runs of 128, then one of 16.
    let mut content = b"q 10 0 0 10 0 0 cm BI /W 100 /H 100 /BPC 8 /CS /G /F /RL ID ".to_vec();
    content.extend([129, 0].repeat(78));
    content.extend([241, 0, 128]);
    content.extend(b" EI Q");
    let data = PdfBuilder::with_content(content, "").build();
    let decoded = |max_decoded_len| {
        let settings = LoadSettings::new().with_max_decoded_len(max_decoded_len);
        let pdf = Pdf::new_with_settings(data.clone(), "", settings).unwrap();
        let cache = InterpreterCache::new();
        let page = &pdf.pages()[0];
        let mut context = Context::new(
            page.initial_transform(false).to_kurbo(),
            Rect::new(0.0, 0.0, 100.0, 100.0),
            &cache,
            pdf.xref(),
            InterpreterSettings::default(),
        );
        let mut images = Images(0);
        interpret_page(page, &mut context, &mut images);

        images.0
    };

    assert_eq!(decoded(None), 1);
    assert_eq!(decoded(Some(9_999)), 0);
    assert_eq!(decoded(Some(10_000)), 1);
}
