// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Descompressor de arquivos de banco de dados comprimidos do DATASUS (.dbc).
//!
//! O formato `.dbc` consiste em uma tabela dBase III/IV (.dbf) cujo cabeçalho de metadados
//! é preservado intacto (com terminador 0x0D) e o corpo de registros tabulares é compactado
//! com o algoritmo PKWARE Data Compression Library (DCL / Blast).

use crate::decoders::blast::BlastDecompressor;
use crate::domain::ports::outbound::{DecompressorPort, PortError};

/// Descompressor de arquivos `.dbc` do DATASUS implementando a porta `DecompressorPort`.
#[derive(Debug, Default, Clone)]
pub struct DbcDecompressor {
    blast: BlastDecompressor,
}

impl DbcDecompressor {
    /// Cria uma nova instância do decodificador DBC.
    ///
    /// # Erros
    ///
    /// Retorna `PortError::DecompressionError` se a inicialização do descompressor Blast falhar.
    pub fn new() -> Result<Self, PortError> {
        Ok(Self {
            blast: BlastDecompressor::new()?,
        })
    }

    /// Descomprime um arquivo ou buffer `.dbc` em bytes de uma tabela `.dbf` canônica.
    ///
    /// # Estrutura do Contêiner DATASUS .dbc
    ///
    /// 1. `bytes[0..=7]`: Versão do dBase e metadados de registros.
    /// 2. `bytes[8..=9]`: Tamanho do cabeçalho DBF em formato Little-Endian (`header_size`).
    /// 3. `bytes[0..header_size - 1]`: Descritores de campos DBF.
    /// 4. O byte `header_size - 1` é finalizado com o terminador `0x0D` (`\r`).
    /// 5. `bytes[header_size..header_size + 4]`: CRC-32 (ISO-HDLC, o mesmo do ZIP) em Little-Endian,
    ///    calculado sobre o cabeçalho original seguido do corpo descompactado.
    /// 6. `bytes[header_size + 4..]`: Fluxo binário PKWARE DCL descomprimido com o algoritmo Blast.
    ///
    /// # Integridade
    ///
    /// Com $H$ o cabeçalho original e $B$ o corpo descompactado, o arquivo só é aceito se
    ///
    /// $$\text{CRC32}(H \mathbin{\Vert} B) = \text{CRC}_{\text{gravado}}$$
    ///
    /// O valor zero significa "não calculado" (é o que grava o `dbf2dbc` do pacote `read.dbc`
    /// do R). Nesse caso a tabela é lida e um aviso informa que a integridade não foi conferida.
    ///
    /// # Erros
    ///
    /// Retorna `PortError::DecompressionError` caso o arquivo seja truncado, possua tamanho de cabeçalho
    /// inválido, ocorra falha na decodificação do fluxo DCL ou o CRC-32 não confira.
    pub fn decompress_dbc(&self, input: &[u8]) -> Result<Vec<u8>, PortError> {
        let mut dbf = Vec::with_capacity(input.len().saturating_mul(4));
        self.decompress_dbc_chunks(input, &mut |chunk| {
            dbf.extend_from_slice(chunk);
            Ok(())
        })?;
        Ok(dbf)
    }

    /// Como [`Self::decompress_dbc`], mas entrega a tabela em blocos: primeiro o cabeçalho, depois
    /// o corpo. O CRC-32 só é conferido no fim; se houver erro, descarte o que já foi lido.
    ///
    /// # Erros
    ///
    /// Os de [`Self::decompress_dbc`] e os que `sink` devolver.
    pub fn decompress_dbc_chunks(
        &self,
        input: &[u8],
        sink: &mut dyn FnMut(&[u8]) -> Result<(), PortError>,
    ) -> Result<(), PortError> {
        if input.len() < 14 {
            return Err(PortError::DecompressionError(format!(
                "Arquivo .dbc inválido ou truncado: possui apenas {} bytes (mínimo exigido: 14)",
                input.len()
            )));
        }

        let header_size = (input[8] as usize) | ((input[9] as usize) << 8);
        if header_size < 32 {
            return Err(PortError::DecompressionError(format!(
                "Tamanho do cabeçalho DBF inválido: {header_size} bytes (mínimo esperado: 32 bytes)"
            )));
        }

        if header_size + 4 > input.len() {
            return Err(PortError::DecompressionError(format!(
                "Inconsistência de cabeçalho DBC: header_size ({header_size}) + 4 excede o tamanho total ({})",
                input.len()
            )));
        }

        // Cabeçalho da tabela DBF reconstruído com o terminador canônico 0x0D
        let mut header = input[..header_size].to_vec();
        header[header_size - 1] = 0x0D;
        sink(&header)?;

        // Descompressão Blast do corpo tabular
        let compressed_body = &input[header_size + 4..];
        let mut crc = flate2::Crc::new();
        crc.update(&input[..header_size]);
        self.blast
            .decompress_chunks(compressed_body, &mut |chunk| {
                crc.update(chunk);
                sink(chunk)
            })?;

        let stored = u32::from_le_bytes([
            input[header_size],
            input[header_size + 1],
            input[header_size + 2],
            input[header_size + 3],
        ]);
        if stored == 0 {
            eprintln!(
                "⚠ [BRHealth Aviso] Arquivo .dbc sem CRC-32: a integridade não pôde ser conferida."
            );
        } else if crc.sum() != stored {
            return Err(PortError::DecompressionError(format!(
                "Arquivo .dbc corrompido: CRC-32 calculado {:08x}, gravado {stored:08x}. Baixe o arquivo de novo",
                crc.sum()
            )));
        }
        Ok(())
    }
}

impl DecompressorPort for DbcDecompressor {
    fn decompress(&self, input: &[u8]) -> Result<Vec<u8>, PortError> {
        self.decompress_dbc(input)
    }

    fn decompress_chunks(
        &self,
        input: &[u8],
        sink: &mut dyn FnMut(&[u8]) -> Result<(), PortError>,
    ) -> Result<(), PortError> {
        self.decompress_dbc_chunks(input, sink)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rejects_empty_input() {
        let decompressor = DbcDecompressor::new().unwrap();
        assert!(decompressor.decompress(&[]).is_err());
    }

    #[test]
    fn test_rejects_truncated_header() {
        let decompressor = DbcDecompressor::new().unwrap();
        let short_data = [3u8; 10];
        assert!(decompressor.decompress(&short_data).is_err());
    }

    const REAL_DBC: &[u8] = include_bytes!("../../tests/fixtures/fontes/BOTUBR22.dbc");

    #[test]
    fn test_flipped_bits_in_real_file_never_change_the_content_silently() {
        let decompressor = DbcDecompressor::new().unwrap();
        let original = decompressor.decompress(REAL_DBC).unwrap();
        let (mut rejected, mut total) = (0, 0);
        for position in (40..REAL_DBC.len()).step_by(41) {
            let mut corrupted = REAL_DBC.to_vec();
            corrupted[position] ^= 0x10;
            total += 1;
            match decompressor.decompress(&corrupted) {
                Err(_) => rejected += 1,
                // Repetir outro trecho igual do histórico gera o mesmo conteúdo: não há dano.
                Ok(content) => assert!(content == original, "byte {position} aceito com erro"),
            }
        }
        assert!(
            rejected * 10 > total * 9,
            "só {rejected} de {total} recusados"
        );
    }

    #[test]
    fn test_zeroed_crc_is_accepted() {
        let decompressor = DbcDecompressor::new().unwrap();
        let mut without_crc = REAL_DBC.to_vec();
        let header_size = usize::from(u16::from_le_bytes([REAL_DBC[8], REAL_DBC[9]]));
        without_crc[header_size..header_size + 4].fill(0);
        assert_eq!(
            decompressor.decompress(&without_crc).unwrap(),
            decompressor.decompress(REAL_DBC).unwrap()
        );
    }
}
