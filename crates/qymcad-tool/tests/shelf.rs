//! WHAT THE READER OF A KIND READ OF A FILE OF THE SHELF: read back as the type it was read as and as no other, and
//! shared with whoever keeps it past the frame, copied for nobody.

use std::sync::Arc;

use qymcad_tool::ShelfRead;

#[test]
fn what_a_file_was_read_as_is_shared_with_every_reader_and_answers_no_other_type() {
    let read = ShelfRead::new(vec![1_u32, 2, 3]);
    let one = read.shared::<Vec<u32>>().expect("read as it was kept");
    let other = read.clone().shared::<Vec<u32>>().expect("read as it was kept");
    assert_eq!(*one, vec![1, 2, 3], "another value answers");
    assert!(Arc::ptr_eq(&one, &other), "what was read is copied for a reader");
    let lent: *const Vec<u32> = read.of::<Vec<u32>>().expect("read as it was kept");
    assert_eq!(lent, Arc::as_ptr(&one), "what is lent and what is shared are two values");
    assert!(read.shared::<String>().is_none(), "read as another type");
}
