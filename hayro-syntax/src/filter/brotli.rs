use crate::filter::predictor;
use crate::object::Dict;
use alloc::vec;
use alloc::vec::Vec;
use brotli_decompressor::{
    Allocator, BrotliDecompressStream, BrotliResult, BrotliState, SliceWrapper, SliceWrapperMut,
};

pub(crate) fn decode(data: &[u8], params: &Dict<'_>, max_len: usize) -> Option<Vec<u8>> {
    predictor::apply(decompress(data, max_len)?, params)
}

fn decompress(data: &[u8], max_len: usize) -> Option<Vec<u8>> {
    let mut state = BrotliState::new(HeapAllocator, HeapAllocator, HeapAllocator);
    let mut available_in = data.len();
    let mut consumed = 0;
    let mut out = Vec::new();
    let mut written = 0;
    let initial = data.len().clamp(512, 32 * 1024);

    loop {
        if written > max_len {
            return None;
        }

        out.resize(
            (out.len() * 2).max(initial).min(max_len.saturating_add(1)),
            0,
        );

        let result = BrotliDecompressStream(
            &mut available_in,
            &mut consumed,
            data,
            &mut (out.len() - written),
            &mut written,
            &mut out,
            &mut 0,
            &mut state,
        );

        match result {
            BrotliResult::NeedsMoreOutput if written > max_len => return None,
            BrotliResult::NeedsMoreOutput => {}
            BrotliResult::ResultSuccess if written > max_len => return None,
            BrotliResult::ResultSuccess => {
                out.truncate(written);

                return Some(out);
            }
            BrotliResult::NeedsMoreInput | BrotliResult::ResultFailure => return None,
        }
    }
}

struct HeapAllocator;

impl<T: Clone + Default> Allocator<T> for HeapAllocator {
    type AllocatedMemory = Buffer<T>;

    fn alloc_cell(&mut self, len: usize) -> Buffer<T> {
        Buffer(vec![T::default(); len])
    }

    fn free_cell(&mut self, _: Buffer<T>) {}
}

#[derive(Default)]
struct Buffer<T>(Vec<T>);

impl<T> SliceWrapper<T> for Buffer<T> {
    fn slice(&self) -> &[T] {
        &self.0
    }
}

impl<T> SliceWrapperMut<T> for Buffer<T> {
    fn slice_mut(&mut self) -> &mut [T] {
        &mut self.0
    }
}

#[cfg(test)]
mod tests {
    use super::decompress;

    #[test]
    fn decompress_too_long() {
        // A million zeros.
        let data = [
            0x5f, 0x3f, 0x42, 0x8f, 0x7f, 0x02, 0x20, 0x1e, 0x0b, 0x04, 0xf2, 0x73, 0x1e, 0x00,
        ];

        assert!(decompress(&data, 999_999).is_none());
        assert_eq!(decompress(&data, 1_000_000).unwrap().len(), 1_000_000);
    }
}
