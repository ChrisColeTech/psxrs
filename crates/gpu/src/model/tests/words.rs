use super::*;

#[test]
fn every_kind_of_value_reads_back_in_order() {
    let mut writer = WordWriter::default();
    writer.word(7);
    writer.flag(true);
    writer.wide(0x1234_5678_9abc_def0);
    writer.optional(None);
    writer.optional(Some(9));
    writer.words(&[1, 2, 3]);
    writer.bytes(b"hello");
    let bytes = writer.into_bytes();
    let mut reader = WordReader::new(&bytes).unwrap();
    assert_eq!(reader.word().unwrap(), 7);
    assert!(reader.flag().unwrap());
    assert_eq!(reader.wide().unwrap(), 0x1234_5678_9abc_def0);
    assert_eq!(reader.optional().unwrap(), None);
    assert_eq!(reader.optional().unwrap(), Some(9));
    assert_eq!(reader.words().unwrap(), [1, 2, 3]);
    assert_eq!(reader.bytes().unwrap(), b"hello");
    reader.finish().unwrap();
}

#[test]
fn a_short_record_or_a_bad_count_is_refused_by_place() {
    let mut writer = WordWriter::default();
    writer.words(&[1, 2, 3]);
    let bytes = writer.into_bytes();
    let cut = WordReader::new(&bytes[..8]).unwrap().words();
    assert!(cut.unwrap_err().contains("words"));
    assert!(WordReader::new(&bytes[..7]).is_err());
    let huge = u32::MAX.to_le_bytes();
    let error = WordReader::new(&huge).unwrap().words().unwrap_err();
    assert!(error.contains("count"), "{error}");
    let mut flag = WordReader::new(&2u32.to_le_bytes()).unwrap();
    assert!(flag.flag().is_err());
}

#[test]
fn words_left_over_are_refused() {
    let mut writer = WordWriter::default();
    writer.word(1);
    writer.word(2);
    let bytes = writer.into_bytes();
    let mut reader = WordReader::new(&bytes).unwrap();
    reader.word().unwrap();
    assert_eq!(reader.finish().unwrap_err(), "1 words left over");
}
