//! Cómo viaja un mensaje entre dos porteros: 4 bytes con la longitud (sin signo, el byte
//! alto primero) y el contenido. Sin la longitud, un flujo cortado parecería un mensaje
//! completo, y una petición rechazada, una respuesta vacía.

use std::io;

use futures::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use libp2p::StreamProtocol;
use libp2p::request_response::Codec;
use social_link::MAX_BODY_BYTES;

/// Nombre y versión del protocolo entre porteros.
pub const PROTOCOL: StreamProtocol = StreamProtocol::new("/social/node/1");

#[derive(Debug, Clone, Default)]
pub struct Bytes;

async fn read(io: &mut (impl AsyncRead + Unpin + Send)) -> io::Result<Vec<u8>> {
    let mut header = [0u8; 4];
    io.read_exact(&mut header).await?;
    let len = usize::try_from(u32::from_be_bytes(header)).unwrap_or(usize::MAX);
    if len > MAX_BODY_BYTES {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // La memoria crece con lo que llega, no con lo que se anuncia.
    let mut body = Vec::new();
    io.take(len as u64).read_to_end(&mut body).await?;
    if body.len() != len {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(body)
}

async fn write(io: &mut (impl AsyncWrite + Unpin + Send), body: &[u8]) -> io::Result<()> {
    let len = u32::try_from(body.len())
        .ok()
        .filter(|_| body.len() <= MAX_BODY_BYTES)
        .ok_or(io::ErrorKind::InvalidInput)?;
    io.write_all(&len.to_be_bytes()).await?;
    io.write_all(body).await?;
    io.close().await
}

impl Codec for Bytes {
    type Protocol = StreamProtocol;
    type Request = Vec<u8>;
    type Response = Vec<u8>;

    async fn read_request<T: AsyncRead + Unpin + Send>(
        &mut self,
        _: &StreamProtocol,
        io: &mut T,
    ) -> io::Result<Vec<u8>> {
        read(io).await
    }

    async fn read_response<T: AsyncRead + Unpin + Send>(
        &mut self,
        _: &StreamProtocol,
        io: &mut T,
    ) -> io::Result<Vec<u8>> {
        read(io).await
    }

    async fn write_request<T: AsyncWrite + Unpin + Send>(
        &mut self,
        _: &StreamProtocol,
        io: &mut T,
        body: Vec<u8>,
    ) -> io::Result<()> {
        write(io, &body).await
    }

    async fn write_response<T: AsyncWrite + Unpin + Send>(
        &mut self,
        _: &StreamProtocol,
        io: &mut T,
        body: Vec<u8>,
    ) -> io::Result<()> {
        write(io, &body).await
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use futures::executor::block_on;
    use futures::io::Cursor;

    use super::*;

    fn read_bytes(wire: &[u8]) -> io::Result<Vec<u8>> {
        block_on(read(&mut Cursor::new(wire)))
    }

    #[test]
    fn a_message_survives_and_a_cut_one_does_not() {
        for body in [Vec::new(), b"hola".to_vec(), vec![1; MAX_BODY_BYTES]] {
            let mut wire = Vec::new();
            block_on(write(&mut wire, &body)).unwrap();
            assert_eq!(read_bytes(&wire).unwrap(), body);
            assert!(read_bytes(&wire[..wire.len() - 1]).is_err());
        }
        assert!(read_bytes(&[]).is_err());
    }

    #[test]
    fn too_long_is_rejected_both_ways() {
        let over = u32::try_from(MAX_BODY_BYTES + 1).unwrap();
        assert!(read_bytes(&over.to_be_bytes()).is_err());
        assert!(read_bytes(&[0xff; 4]).is_err());
        assert!(block_on(write(&mut Vec::new(), &vec![0; MAX_BODY_BYTES + 1])).is_err());
    }
}
