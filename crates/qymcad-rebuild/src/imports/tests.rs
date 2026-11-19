//! The reads kept for the buffers they were made from.

use super::*;

fn solids(tag: u8) -> Arc<[ShapeBytes]> {
    vec![ShapeBytes::new(vec![tag])].into()
}

/// A read is found again for the very buffer it was made from and its format, not for another buffer of the same
/// bytes, nor for the buffer read as another format; a buffer the document let go is let go at the next keep.
#[test]
fn a_read_is_kept_for_its_buffer() {
    let reads = ImportReads::default();
    let file: Arc<[u8]> = vec![1, 2, 3].into();
    let same_bytes: Arc<[u8]> = vec![1, 2, 3].into();
    let step = ImportFile { bytes: &file, format: ExactFormat::Step };
    assert!(reads.kept(step).is_none(), "nothing kept yet");
    reads.keep(step, solids(7));
    assert_eq!(reads.kept(step).as_deref(), Some(&solids(7)[..]), "kept for its buffer");
    assert!(reads.kept(ImportFile { bytes: &same_bytes, format: ExactFormat::Step }).is_none(), "another buffer");
    assert!(reads.kept(ImportFile { bytes: &file, format: ExactFormat::Iges }).is_none(), "another format");
    let held = Arc::clone(&file);
    drop(file);
    reads.keep(ImportFile { bytes: &same_bytes, format: ExactFormat::Step }, solids(8));
    assert!(reads.kept(ImportFile { bytes: &held, format: ExactFormat::Step }).is_some(), "still held");
    drop(held);
    reads.keep(ImportFile { bytes: &same_bytes, format: ExactFormat::Iges }, solids(9));
    let kept = reads.kept.lock().unwrap_or_else(PoisonError::into_inner).len();
    assert_eq!(kept, 2, "the buffer let go is gone, the two reads of the held one stay");
}
