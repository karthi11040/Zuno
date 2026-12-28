//! Who is waiting for connections, and on which port.
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::NetworkManagement::IpHelper::{GetExtendedTcpTable, TCP_TABLE_OWNER_PID_LISTENER};
use windows::Win32::System::Diagnostics::ToolHelp::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Port {
    pub port: u16,
    pub pid: u32,
    pub name: String,
}

/// Listening TCP ports, lowest first, without those of the system itself.
pub fn listening() -> Vec<Port> {
    let names = processes();
    let mut out = vec![];
    // IPv4 and IPv6: words per row, and where the port and the process are in one.
    for (family, row, port, pid) in [(2u32, 6usize, 2usize, 5usize), (23, 14, 5, 13)] {
        let mut size = 0u32;
        unsafe { GetExtendedTcpTable(None, &mut size, false, family, TCP_TABLE_OWNER_PID_LISTENER, 0) };
        let mut buf = vec![0u32; size as usize / 4 + 64];
        size = (buf.len() * 4) as u32;
        if unsafe { GetExtendedTcpTable(Some(buf.as_mut_ptr() as _), &mut size, false, family, TCP_TABLE_OWNER_PID_LISTENER, 0) } != 0 {
            continue;
        }
        for r in buf[1..].chunks_exact(row).take(buf[0] as usize) {
            let (port, pid) = ((r[port] as u16).swap_bytes(), r[pid]);
            let name = names.iter().find(|n| n.0 == pid).map_or(String::new(), |n| n.1.clone());
            if pid > 4 {
                out.push(Port { port, pid, name });
            }
        }
    }
    out.sort_by_key(|p| (p.port, p.pid));
    out.dedup_by_key(|p| (p.port, p.pid));
    out
}

fn processes() -> Vec<(u32, String)> {
    let mut out = vec![];
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut e).is_ok();
        while more {
            out.push((e.th32ProcessID, crate::util::text(&e.szExeFile)));
            more = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_a_port_we_open() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        assert!(super::listening().iter().any(|p| p.port == port && p.pid == std::process::id() && !p.name.is_empty()));
    }
}
