use player_rtsp_hls_bridge::Bridge;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;
use url::Url;

#[test]
fn a_stalled_request_expires_and_the_next_fragmented_request_completes() {
    let origin = TcpListener::bind(("127.0.0.1", 0)).expect("loopback origin");
    let origin_addr = origin.local_addr().expect("origin address");
    let bridge = Bridge::start(&format!("rtsp://{origin_addr}/clock")).expect("bridge");
    let playlist = Url::parse(bridge.playlist_url()).expect("playlist URL");
    let address = ("127.0.0.1", playlist.port().expect("bridge port"));

    let mut idle = TcpStream::connect(address).expect("idle connection");
    idle.set_read_timeout(Some(Duration::from_secs(2)))
        .expect("client deadline");
    idle.write_all(b"GET ").expect("partial request");
    assert_eq!(
        idle.read(&mut [0]).expect("server closed the idle request"),
        0
    );

    let mut client = TcpStream::connect(address).expect("next connection");
    client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .expect("client deadline");
    write!(
        client,
        "GET {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r",
        playlist.path(),
        address.1
    )
    .expect("request without final newline");
    // Cross a socket poll interval while the server waits for the last header byte.
    std::thread::sleep(Duration::from_millis(150));
    client.write_all(b"\n").expect("complete the headers");
    let mut response = String::new();
    client
        .read_to_string(&mut response)
        .expect("playlist response");
    assert!(
        response.starts_with("HTTP/1.1 503 Service Unavailable\r\n"),
        "{response}"
    );
}
