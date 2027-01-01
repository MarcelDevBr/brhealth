// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Ponte entre um download assíncrono e um leitor bloqueante.

use std::io::{self, Read};

use bytes::{Buf, Bytes};
use tokio::sync::mpsc;

/// Blocos em trânsito. Limita a memória quando o download é mais rápido que a leitura.
const BLOCKS_IN_FLIGHT: usize = 64;

pub(super) type Block = io::Result<Bytes>;

/// Leitor alimentado por uma tarefa de download. Descartá-lo encerra o download.
pub(super) struct ChannelReader {
    receiver: mpsc::Receiver<Block>,
    current: Bytes,
}

pub(super) fn channel() -> (mpsc::Sender<Block>, ChannelReader) {
    let (sender, receiver) = mpsc::channel(BLOCKS_IN_FLIGHT);
    let current = Bytes::new();
    (sender, ChannelReader { receiver, current })
}

impl Read for ChannelReader {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        while self.current.is_empty() {
            match self.receiver.blocking_recv() {
                Some(block) => self.current = block?,
                None => return Ok(0),
            }
        }
        let n = output.len().min(self.current.len());
        self.current.copy_to_slice(&mut output[..n]);
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_reader_joins_blocks_and_reports_interruption() {
        let (sender, mut reader) = channel();
        for block in [&b"abc"[..], b"", b"de"] {
            sender.send(Ok(Bytes::from_static(block))).await.unwrap();
        }
        sender.send(Err(io::Error::other("queda"))).await.unwrap();
        drop(sender);

        let (text, error) = tokio::task::spawn_blocking(move || {
            let mut text = Vec::new();
            let error = reader.read_to_end(&mut text).unwrap_err();
            (text, error)
        })
        .await
        .unwrap();
        assert_eq!(text, b"abcde");
        assert_eq!(error.to_string(), "queda");
    }
}
