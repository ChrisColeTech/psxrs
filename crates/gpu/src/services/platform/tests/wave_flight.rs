use super::WaveFlight;
use crate::services::executor::DeviceWrites;

#[test]
fn a_flight_with_no_stream_never_waits() {
    let flight = WaveFlight::default();
    flight.before_host(0x1000, 4, false).unwrap();
    flight.before_host(0x1000, 4, true).unwrap();
    flight.send().unwrap();
    assert_eq!(flight.retire().unwrap(), None);
    assert_eq!(flight.queued_word(0x1000), None);
}
