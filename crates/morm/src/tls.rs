//! TLS for TCP connections, with the `tls` feature (R-0048): rustls, with
//! aws-lc-rs as its crypto provider, behind `tokio-postgres`'s TLS traits. The
//! connector and its certificates load only for a connection whose `sslmode`
//! asks for TLS on a TCP host; a Unix socket never uses it (R-1277).
//!
//! `require` and `prefer` encrypt without checking the certificate, as libpq
//! does, unless `sslrootcert` is set, which checks the chain as `verify-ca`
//! does, with no fallback to an unencrypted connection when it fails;
//! `verify-ca` checks the chain against `sslrootcert`; `verify-full` also
//! checks that the certificate names the host.

use std::fmt;
use std::future::Future;
use std::io;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll, ready};

use morm_core::config::{Connection, SslMode};
use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use rustls::{
    CertificateError, ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme,
};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio_postgres::tls::{ChannelBinding, TlsConnect, TlsStream};

use crate::wire::{Layer, Wire, Writer};
use crate::{Error, Result};

/// A connection's TLS settings, loaded once.
pub(crate) struct Tls {
    config: Arc<ClientConfig>,
}

fn config_error(message: String) -> Error {
    Error::Config {
        message: message.into(),
    }
}

fn certificates(path: &Path, setting: &str) -> Result<Vec<CertificateDer<'static>>> {
    let certs: Vec<_> = CertificateDer::pem_file_iter(path)
        .and_then(|iter| iter.collect::<std::result::Result<_, _>>())
        .map_err(|e| config_error(format!("{setting}: {} can't be read: {e}", path.display())))?;
    if certs.is_empty() {
        return Err(config_error(format!(
            "{setting}: {} holds no PEM certificate",
            path.display()
        )));
    }
    Ok(certs)
}

impl Tls {
    /// Loads the CA and client certificates `connection` names, for the mode
    /// its `sslmode` asks for.
    pub(crate) fn new(connection: &Connection) -> Result<Tls> {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let mode = connection.sslmode;
        let roots = match &connection.sslrootcert {
            Some(path) => {
                let mut store = RootCertStore::empty();
                for cert in certificates(path, "sslrootcert")? {
                    store.add(cert).map_err(|e| {
                        config_error(format!(
                            "sslrootcert: {} holds a certificate rustls can't use: {e}",
                            path.display()
                        ))
                    })?;
                }
                Some(Arc::new(store))
            }
            None if matches!(mode, SslMode::VerifyCa | SslMode::VerifyFull) => {
                return Err(config_error(format!(
                    "sslmode = \"{}\" checks the server's certificate against sslrootcert, which \
                     is set nowhere: set sslrootcert, or MORM_DB_SSLROOTCERT, to the CA \
                     certificate file",
                    mode.as_str()
                )));
            }
            None => None,
        };
        let verifier: Arc<dyn ServerCertVerifier> = match roots {
            None => Arc::new(Unchecked(provider.clone())),
            Some(roots) => {
                let webpki = WebPkiServerVerifier::builder_with_provider(roots, provider.clone())
                    .build()
                    .map_err(|e| config_error(format!("sslrootcert: {e}")))?;
                if mode == SslMode::VerifyFull {
                    webpki
                } else {
                    Arc::new(ChainOnly(webpki))
                }
            }
        };
        let builder = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| config_error(format!("TLS: {e}")))?
            .dangerous()
            .with_custom_certificate_verifier(verifier);
        let config = match (&connection.sslcert, &connection.sslkey) {
            (Some(cert), Some(key)) => {
                let certs = certificates(cert, "sslcert")?;
                let key = PrivateKeyDer::from_pem_file(key).map_err(|e| {
                    config_error(format!("sslkey: {} can't be read: {e}", key.display()))
                })?;
                builder
                    .with_client_auth_cert(certs, key)
                    .map_err(|e| config_error(format!("sslcert and sslkey: {e}")))?
            }
            (None, None) => builder.with_no_client_auth(),
            _ => {
                return Err(config_error(
                    "sslcert and sslkey go together: set both, or neither".to_owned(),
                ));
            }
        };
        Ok(Tls {
            config: Arc::new(config),
        })
    }

    /// The handshake for one connection to the TCP host `domain`; `wire`
    /// then watches the messages inside the stream.
    pub(crate) fn connect_for(&self, domain: &str, wire: Option<Arc<Wire>>) -> io::Result<Connect> {
        let name = ServerName::try_from(domain.to_owned())
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        Ok(Connect {
            config: self.config.clone(),
            name,
            wire,
        })
    }
}

/// `require` with no `sslrootcert`: the handshake's signatures are checked,
/// the certificate isn't, as libpq does.
#[derive(Debug)]
struct Unchecked(Arc<CryptoProvider>);

impl ServerCertVerifier for Unchecked {
    fn verify_server_cert(
        &self,
        _: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> std::result::Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

/// `verify-ca`: the chain is checked, the host name isn't.
#[derive(Debug)]
struct ChainOnly(Arc<WebPkiServerVerifier>);

impl ServerCertVerifier for ChainOnly {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp: &[u8],
        now: UnixTime,
    ) -> std::result::Result<ServerCertVerified, rustls::Error> {
        match self
            .0
            .verify_server_cert(end_entity, intermediates, server_name, ocsp, now)
        {
            Err(rustls::Error::InvalidCertificate(
                CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. },
            )) => Ok(ServerCertVerified::assertion()),
            other => other,
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        self.0.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        self.0.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.supported_verify_schemes()
    }
}

/// One connection's handshake, for its host.
pub(crate) struct Connect {
    config: Arc<ClientConfig>,
    name: ServerName<'static>,
    wire: Option<Arc<Wire>>,
}

impl<S> TlsConnect<S> for Connect
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    type Stream = Stream<S>;
    type Error = io::Error;
    // Opening a connection isn't a hot path, so the handshake is boxed.
    type Future = Pin<Box<dyn Future<Output = io::Result<Stream<S>>> + Send>>;

    fn connect(self, socket: S) -> Self::Future {
        Box::pin(async move {
            // The handshake isn't the driver's messages.
            if let Some(wire) = &self.wire {
                wire.encrypted();
            }
            let stream = tokio_rustls::TlsConnector::from(self.config)
                .connect(self.name, socket)
                .await?;
            Ok(Stream {
                inner: stream,
                wire: self.wire,
                writer: Writer::default(),
            })
        })
    }
}

/// A TLS stream to the server, over the socket morm opened (review 3's
/// S14-22).
pub(crate) struct Stream<S> {
    inner: tokio_rustls::client::TlsStream<S>,
    wire: Option<Arc<Wire>>,
    writer: Writer,
}

impl<S> fmt::Debug for Stream<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Stream")
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> AsyncRead for Stream<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buf.filled().len();
        let read = Pin::new(&mut self.inner).poll_read(cx, buf);
        if let (Some(wire), Poll::Ready(Ok(()))) = (&self.wire, &read) {
            wire.got(Layer::Tls, &buf.filled()[before..]);
        }
        read
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> AsyncWrite for Stream<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = &mut *self;
        let inner = Pin::new(&mut this.inner);
        this.writer
            .poll_write(this.wire.as_deref(), Layer::Tls, inner, cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = &mut *self;
        let mut inner = Pin::new(&mut this.inner);
        ready!(this.writer.poll_out(inner.as_mut(), cx))?;
        inner.poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = &mut *self;
        let mut inner = Pin::new(&mut this.inner);
        ready!(this.writer.poll_out(inner.as_mut(), cx))?;
        inner.poll_shutdown(cx)
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> TlsStream for Stream<S> {
    // No channel binding: SCRAM authenticates without it.
    fn channel_binding(&self) -> ChannelBinding {
        ChannelBinding::none()
    }
}
