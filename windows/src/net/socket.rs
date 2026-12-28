use anyhow::Result;
use std::net::{SocketAddr, UdpSocket};
use std::time::Duration;

use super::packet::MAX_DATAGRAM;

pub struct BridgeSocket {
    inner: UdpSocket,
}

impl BridgeSocket {
    pub fn bind(addr: &str) -> Result<Self> {
        let inner = UdpSocket::bind(addr)?;
        inner.set_read_timeout(Some(Duration::from_millis(20)))?;
        Ok(Self { inner })
    }

    pub fn local_addr(&self) -> Result<SocketAddr> {
        Ok(self.inner.local_addr()?)
    }

    pub fn send_to(&self, data: &[u8], target: SocketAddr) -> Result<usize> {
        Ok(self.inner.send_to(data, target)?)
    }

    pub fn recv_from(&self) -> Result<Option<(Vec<u8>, SocketAddr)>> {
        let mut buf = [0u8; MAX_DATAGRAM + 64];
        match self.inner.recv_from(&mut buf) {
            Ok((n, addr)) => Ok(Some((buf[..n].to_vec(), addr))),
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                Ok(None)
            }
            Err(e) => Err(e.into()),
        }
    }
}
