//! Read-only parsing of Android TCP tables. Remote addresses are not retained.

/// Extract listening local ports from a readable `/proc/net/tcp` or `tcp6` table.
/// Permission errors or malformed records are errors, not evidence of closed ports.
pub fn listening_ports(table: &str) -> Result<Vec<u16>, String> {
    let mut lines = table.lines().filter(|line| !line.trim().is_empty());
    let header = lines.next().ok_or("empty TCP table")?;
    if !header.contains("local_address") || !header.contains("st") {
        return Err("unrecognized or unreadable TCP table".into());
    }
    let mut ports = Vec::new();
    for line in lines {
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.len() < 4 {
            return Err("malformed TCP table row".into());
        }
        if fields[3] == "0A" {
            let (_, hex_port) = fields[1].rsplit_once(':').ok_or("missing TCP port")?;
            ports.push(u16::from_str_radix(hex_port, 16).map_err(|_| "invalid TCP port")?);
        }
    }
    ports.sort_unstable();
    ports.dedup();
    Ok(ports)
}
