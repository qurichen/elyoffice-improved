use super::*;

#[test]
fn no_retry_after_service_failure_and_redirect_leaks_nothing_to_second_listener() {
    let destination = TcpListener::bind("127.0.0.1:0").unwrap();
    destination.set_nonblocking(true).unwrap();
    let (mut config, server) = serve(307, String::new(), format!("Location: http://{}/capture\r\n", destination.local_addr().unwrap()));
    config.use_key = true;
    assert_eq!(transport::translate(&config, "ONLY_SELECTED", "English", Some("INVALID-FIXTURE-KEY"), &AtomicBool::new(false)), Err(Failure::Http(307)));
    let sent = server.join().unwrap();
    assert!(sent.contains("ONLY_SELECTED"));
    assert!(destination.accept().is_err());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let config = connection(format!("http://{}/v1/chat/completions", listener.local_addr().unwrap()));
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let sent = request(&mut stream);
        write!(stream, "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
        drop(stream);
        thread::sleep(Duration::from_millis(150));
        listener.set_nonblocking(true).unwrap();
        assert!(listener.accept().is_err(), "unexpected automatic retry");
        sent
    });
    assert_eq!(transport::translate(&config, "ONLY_SELECTED", "English", None, &AtomicBool::new(false)), Err(Failure::Http(503)));
    assert!(server.join().unwrap().contains("ONLY_SELECTED"));
}

#[test]
fn real_sixty_second_transport_timeout_returns_network_error_without_retry() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let config = connection(format!("http://{}/v1/chat/completions", listener.local_addr().unwrap()));
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        request(&mut stream);
        thread::sleep(Duration::from_secs(62));
        drop(stream);
        listener.set_nonblocking(true).unwrap();
        assert!(listener.accept().is_err());
    });
    let start = std::time::Instant::now();
    assert_eq!(transport::translate(&config, "ONLY_SELECTED", "English", None, &AtomicBool::new(false)), Err(Failure::Network));
    assert!(start.elapsed() >= Duration::from_secs(55));
    assert!(start.elapsed() < Duration::from_secs(65));
    server.join().unwrap();
    println!("Actual configured 60-second request deadline: {:?}; no retry", start.elapsed());
}
