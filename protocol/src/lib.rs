use std::fmt::Debug;
use std::io::{Error, ErrorKind, Result};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};

use bytes::{BufMut as _, BytesMut};
use uuid::Uuid;

pub trait Encode {
    fn encode(&self, buf: &mut BytesMut) -> Result<()>;
}

pub trait Decode: Sized {
    fn decode(buf: &mut &[u8]) -> Result<Self>;
}

impl Encode for u8 {
    fn encode(&self, buf: &mut BytesMut) -> Result<()> {
        buf.put_u8(*self);

        Ok(())
    }
}

impl Decode for u8 {
    fn decode(buf: &mut &[u8]) -> Result<Self> {
        Ok(u8::from_le_bytes(read_array(buf)?))
    }
}

impl Encode for u16 {
    fn encode(&self, buf: &mut BytesMut) -> Result<()> {
        buf.put_u16_le(*self);

        Ok(())
    }
}

impl Decode for u16 {
    fn decode(buf: &mut &[u8]) -> Result<Self> {
        Ok(u16::from_le_bytes(read_array(buf)?))
    }
}

impl Encode for u32 {
    fn encode(&self, buf: &mut BytesMut) -> Result<()> {
        let mut value = *self;
        while value >= 0x80 {
            buf.put_u8((value as u8 & 0x7F) | 0x80);
            value >>= 7;
        }
        buf.put_u8(value as u8);

        Ok(())
    }
}

impl Decode for u32 {
    fn decode(buf: &mut &[u8]) -> Result<Self> {
        let mut value = 0u32;
        for shift in (0..35).step_by(7) {
            let byte = u8::decode(buf)?;

            value |= ((byte & 0x7F) as u32) << shift;

            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }

        Err(Error::from(ErrorKind::InvalidData))
    }
}

impl Encode for u64 {
    fn encode(&self, buf: &mut BytesMut) -> Result<()> {
        buf.put_u64_le(*self);

        Ok(())
    }
}

impl Decode for u64 {
    fn decode(buf: &mut &[u8]) -> Result<Self> {
        Ok(u64::from_le_bytes(read_array(buf)?))
    }
}

impl Encode for f32 {
    fn encode(&self, buf: &mut BytesMut) -> Result<()> {
        buf.put_f32_le(*self);

        Ok(())
    }
}

impl Decode for f32 {
    fn decode(buf: &mut &[u8]) -> Result<Self> {
        Ok(f32::from_le_bytes(read_array(buf)?))
    }
}

#[derive(Debug)]
pub struct Point3(pub [f32; 3], pub u32);

impl Encode for Point3 {
    fn encode(&self, buf: &mut BytesMut) -> Result<()> {
        self.0.encode(buf)?;
        self.1.encode(buf)
    }
}

impl Decode for Point3 {
    fn decode(buf: &mut &[u8]) -> Result<Self> {
        Ok(Self(Decode::decode(buf)?, Decode::decode(buf)?))
    }
}

impl Encode for Uuid {
    fn encode(&self, buf: &mut BytesMut) -> Result<()> {
        let (d1, d2, d3, d4) = self.as_fields();
        buf.put_u32_le(d1);
        buf.put_u16_le(d2);
        buf.put_u16_le(d3);
        buf.put_slice(d4);

        Ok(())
    }
}

impl Decode for Uuid {
    fn decode(buf: &mut &[u8]) -> Result<Self> {
        Ok(Self::from_bytes_le(read_array(buf)?))
    }
}

impl Encode for SocketAddr {
    fn encode(&self, buf: &mut BytesMut) -> Result<()> {
        match self {
            Self::V4(addr) => {
                buf.put_u16_le(2);
                buf.put_u16_le(addr.port());
                buf.put_slice(&addr.ip().octets());
                buf.put_bytes(0, 20);
            }
            Self::V6(addr) => {
                buf.put_u16_le(23);
                buf.put_u16_le(addr.port());
                buf.put_u32_le(addr.flowinfo());
                buf.put_slice(&addr.ip().octets());
                buf.put_u32_le(addr.scope_id());
            }
        }

        Ok(())
    }
}

impl Decode for SocketAddr {
    fn decode(buf: &mut &[u8]) -> Result<Self> {
        match u16::from_le_bytes(read_array(buf)?) {
            2 => {
                let port = u16::from_le_bytes(read_array(buf)?);
                let ip = Ipv4Addr::from(read_array(buf)?);

                read_array::<20>(buf)?;

                Ok(Self::V4(SocketAddrV4::new(ip, port)))
            }
            23 => {
                let port = u16::from_le_bytes(read_array(buf)?);
                let flowinfo = u32::from_le_bytes(read_array(buf)?);
                let ip = Ipv6Addr::from(read_array(buf)?);
                let scope_id = u32::from_le_bytes(read_array(buf)?);

                Ok(Self::V6(SocketAddrV6::new(ip, port, flowinfo, scope_id)))
            }
            _ => Err(Error::from(ErrorKind::InvalidData)),
        }
    }
}

impl<T: Encode> Encode for Option<T> {
    fn encode(&self, buf: &mut BytesMut) -> Result<()> {
        match self {
            None => 0u8.encode(buf),
            Some(value) => {
                1u8.encode(buf)?;
                value.encode(buf)
            }
        }
    }
}

impl<T: Decode> Decode for Option<T> {
    fn decode(buf: &mut &[u8]) -> Result<Self> {
        match u8::decode(buf)? {
            0 => Ok(None),
            1 => Ok(Some(T::decode(buf)?)),
            _ => Err(Error::from(ErrorKind::InvalidData)),
        }
    }
}

impl<T: Encode, const N: usize> Encode for [T; N] {
    fn encode(&self, buf: &mut BytesMut) -> Result<()> {
        for value in self {
            value.encode(buf)?;
        }

        Ok(())
    }
}

impl<T: Decode, const N: usize> Decode for [T; N] {
    fn decode(buf: &mut &[u8]) -> Result<Self> {
        (0..N)
            .map(|_| T::decode(buf))
            .collect::<Result<Vec<_>>>()?
            .try_into()
            .map_err(|_| Error::from(ErrorKind::InvalidData))
    }
}

fn read_array<const N: usize>(buf: &mut &[u8]) -> Result<[u8; N]> {
    let (bytes, _buf) = buf.split_at_checked(N).ok_or(ErrorKind::UnexpectedEof)?;
    *buf = _buf;

    Ok(bytes.try_into().unwrap())
}
