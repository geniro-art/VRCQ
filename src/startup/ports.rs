//! IPv4 ports owned by local processes, from the IP Helper tables.
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::c_void,
    ptr,
};
use windows_sys::Win32::{
    Foundation::ERROR_INSUFFICIENT_BUFFER,
    NetworkManagement::IpHelper::{
        GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID,
        MIB_UDPROW_OWNER_PID, MIB_UDPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER,
        UDP_TABLE_OWNER_PID,
    },
    Networking::WinSock::AF_INET,
};

/// Read a table that starts with a DWORD row count, followed by its rows.
///
/// # Safety
/// `query` must fill the buffer with such a table, whose rows start at `offset`
/// and are `Row`: a repr(C) struct made only of DWORDs.
unsafe fn read_table<Row: Copy>(
    offset: usize,
    query: impl Fn(*mut c_void, &mut u32) -> u32,
) -> Option<Vec<Row>> {
    let mut size = 0;
    if query(ptr::null_mut(), &mut size) != ERROR_INSUFFICIENT_BUFFER
        || !(4..=2 * 1024 * 1024).contains(&size)
    {
        return None;
    }
    let mut buf = vec![0u32; (size as usize).div_ceil(size_of::<u32>())];
    if query(buf.as_mut_ptr().cast(), &mut size) != 0 {
        return None;
    }
    let bytes = size_of_val(buf.as_slice()).checked_sub(offset)?;
    let count = buf[0] as usize;
    if count > bytes / size_of::<Row>() {
        return None;
    }
    // SAFETY: the buffer is initialized and DWORD-aligned, like the rows. The
    // entry count is bounded by its capacity.
    let rows = unsafe { std::slice::from_raw_parts(buf.as_ptr().byte_add(offset).cast(), count) };
    Some(rows.to_vec())
}

/// The single loopback port on which this process listens.
pub(super) fn listener(pid: u32) -> Option<u16> {
    // SAFETY: TCP_TABLE_OWNER_PID_LISTENER selects MIB_TCPTABLE_OWNER_PID.
    let rows = unsafe {
        read_table(
            std::mem::offset_of!(MIB_TCPTABLE_OWNER_PID, table),
            |buffer, size| {
                GetExtendedTcpTable(
                    buffer,
                    size,
                    0,
                    AF_INET.into(),
                    TCP_TABLE_OWNER_PID_LISTENER,
                    0,
                )
            },
        )?
    };
    loopback_listener(&rows, pid)
}

fn loopback_listener(rows: &[MIB_TCPROW_OWNER_PID], pid: u32) -> Option<u16> {
    let mut ports = rows
        .iter()
        .filter(|r| r.dwOwningPid == pid && r.dwLocalAddr.to_ne_bytes() == [127, 0, 0, 1])
        .map(|r| u16::from_be(r.dwLocalPort as u16))
        .filter(|&port| port >= 1024);
    let port = ports.next()?;
    ports.next().is_none().then_some(port)
}

/// UDP ports that these processes have open for local traffic.
pub(super) fn receivers(pids: &BTreeSet<u32>) -> BTreeMap<u16, u32> {
    // SAFETY: UDP_TABLE_OWNER_PID selects MIB_UDPTABLE_OWNER_PID.
    let rows: Vec<MIB_UDPROW_OWNER_PID> = unsafe {
        read_table(
            std::mem::offset_of!(MIB_UDPTABLE_OWNER_PID, table),
            |buffer, size| {
                GetExtendedUdpTable(buffer, size, 0, AF_INET.into(), UDP_TABLE_OWNER_PID, 0)
            },
        )
    }
    .unwrap_or_default();
    rows.iter()
        .filter(|row| {
            pids.contains(&row.dwOwningPid)
                && matches!(row.dwLocalAddr.to_ne_bytes(), [0, 0, 0, 0] | [127, 0, 0, 1])
        })
        .map(|row| (u16::from_be(row.dwLocalPort as u16), row.dwOwningPid))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_requires_one_loopback_listener_owned_by_the_game() {
        let row = |pid, ip, port: u16| MIB_TCPROW_OWNER_PID {
            dwOwningPid: pid,
            dwLocalAddr: u32::from_ne_bytes(ip),
            dwLocalPort: u32::from(port.to_be()),
            ..Default::default()
        };
        let local = [127, 0, 0, 1];
        let mut rows = vec![
            row(20, local, 50100),
            row(10, [0; 4], 50101),
            row(10, [192, 0, 2, 1], 50102),
            row(10, local, 80),
        ];
        assert_eq!(loopback_listener(&rows, 10), None);
        rows.push(row(10, local, 54895));
        assert_eq!(loopback_listener(&rows, 10), Some(54895));
        rows.push(row(10, local, 54896));
        assert_eq!(loopback_listener(&rows, 10), None);
    }
}
