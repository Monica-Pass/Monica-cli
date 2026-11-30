use super::*;
use std::net::TcpListener;

#[test]
fn future_descriptor_is_reported_even_if_its_shape_changes() {
    let error = parse_descriptor(br#"{"version":2,"transport":"pipe"}"#).err();
    assert_eq!(error, Some(E::DesktopProtocolMismatch));
    assert_eq!(
        parse_descriptor(br#"{"version":1,"new":true}"#).err(),
        Some(E::InvalidConfig)
    );
}

#[test]
fn an_untrusted_loopback_listener_never_receives_the_query() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let imposter = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let mut challenge = [0; 32];
        socket.read_exact(&mut challenge).unwrap();
        socket.write_all(&[0; 64]).unwrap();
        let mut rest = Vec::new();
        socket.read_to_end(&mut rest).unwrap();
        assert!(rest.is_empty());
    });
    let d = Descriptor {
        version: 1,
        port,
        key: hex::encode([17; 32]),
    };
    assert_eq!(
        exchange(&d, json!({"op":"search","query":"private fixture"})),
        Err(E::Unauthorized)
    );
    imposter.join().unwrap();
}
