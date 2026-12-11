use native_contracts::{Action, CaptureMode, Error, Request, encode_frame, read_frame};
use serde_json::json;
use std::io::Cursor;

const ID: &str = "d44ebfed-6790-4174-9f22-be98fc0e11eb";

#[test]
fn versioned_actions_round_trip_on_a_stream() {
    let request = Request::new(ID, "native.run", Action::CaptureOpen { mode: CaptureMode::Region }).unwrap();
    let first = encode_frame(&request).unwrap();
    let mut stream = Cursor::new([first.clone(), first].concat());
    assert_eq!(read_frame(&mut stream).unwrap(), request);
    assert_eq!(read_frame(&mut stream).unwrap(), request);
}

#[test]
fn rejects_unknown_actions_major_versions_and_large_allocations() {
    let mut request = json!({
        "protocol": {"major": 2, "minor": 0},
        "request_id": ID,
        "sender": "native.run",
        "action": "srez.capture.open",
        "action_version": 1,
        "arguments": {"mode": "region"}
    });
    assert!(matches!(Request::decode(&serde_json::to_vec(&request).unwrap()), Err(Error::UnsupportedProtocol)));
    request["protocol"]["major"] = 1.into();
    request["action"] = "run.shell".into();
    assert!(matches!(Request::decode(&serde_json::to_vec(&request).unwrap()), Err(Error::UnknownAction)));
    let mut big = Cursor::new(u32::MAX.to_le_bytes());
    assert!(matches!(read_frame(&mut big), Err(Error::FrameSize)));
}
