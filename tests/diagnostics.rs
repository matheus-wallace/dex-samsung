use dex_protocol::diagnostics::listening_ports;

#[test]
fn only_listening_local_ports_are_retained() {
    let table = "  sl local_address rem_address st tx_queue\n\
        0: 0100007F:786E 00000000:0000 0A 00000000\n\
        1: 0100007F:786F 0100007F:1234 01 00000000\n\
        2: 00000000000000000000000000000000:786E 00000000000000000000000000000000:0000 0A 00000000\n";
    assert_eq!(listening_ports(table).unwrap(), vec![30830]);
}

#[test]
fn permission_denial_and_corruption_are_not_closed_ports() {
    for table in [
        "",
        "cat: /proc/net/tcp: Permission denied",
        "sl local_address st\n0: bad x 0A",
        "sl local_address st\nbad row",
    ] {
        assert!(listening_ports(table).is_err());
    }
}

#[test]
fn readable_empty_table_has_no_listeners() {
    assert_eq!(
        listening_ports("sl local_address rem_address st\n").unwrap(),
        Vec::<u16>::new()
    );
}
