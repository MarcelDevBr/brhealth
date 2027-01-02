// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Células S2 (S2 Geometry): identificadores `S2CellId` de 64 bits, compatíveis com as
//! bibliotecas do Google, BigQuery e PostGIS.
//!
//! Referência: S2 Geometry, *S2 Cell Hierarchy* e *Earthmark, S2 Cells*
//! (<https://s2geometry.io/devguide/s2cell_hierarchy>).
//!
//! 1. Ponto na esfera unitária, com $\phi$ = latitude e $\theta$ = longitude:
//!    $$(x, y, z) = (\cos\phi \cos\theta,\; \cos\phi \sin\theta,\; \sin\phi)$$
//! 2. Projeção na face do cubo de maior coordenada absoluta: $(u, v) \in [-1, 1]^2$.
//! 3. Transformação quadrática, que aproxima as áreas das células:
//!    $$s = \begin{cases} \frac{1}{2}\sqrt{1 + 3u} & u \ge 0 \\ 1 - \frac{1}{2}\sqrt{1 - 3u} & u < 0 \end{cases}$$
//! 4. Quantização em $i, j \in [0, 2^{30})$ e posição na curva de Hilbert da face, com 60 bits:
//!    $$\text{id} = (\text{face} \ll 61) \lor (\text{pos} \ll 1) \lor 1$$
//! 5. No nível $L$, o último bit ligado é $2^{2(30 - L)}$ e os bits abaixo dele são zero.

use std::f64::consts::PI;
use std::sync::Arc;

use arrow::array::{Array, AsArray, RecordBatch, UInt64Array};
use arrow::datatypes::{DataType, Field, Schema};

use crate::domain::ports::outbound::PortError;

/// Nível de resolução padrão municipal no S2 (~10 km de raio médio - Nível 10).
pub const DEFAULT_S2_MUNICIPAL_LEVEL: u8 = 10;

/// Nível de resolução padrão intraurbano no S2 (~1 km de raio médio - Nível 13).
pub const DEFAULT_S2_INTRAURBAN_LEVEL: u8 = 13;

/// Nível de resolução de alta precisão residencial (~150 m - Nível 16).
pub const DEFAULT_S2_HIGH_PRECISION_LEVEL: u8 = 16;

const MAX_LEVEL: u8 = 30;

/// Converte coordenadas geográficas (latitude, longitude em graus) para um identificador de 64 bits `S2CellId`.
///
/// O nível de resolução varia entre $0$ (face inteira do planeta) e $30$ (~centímetros).
pub fn coord_to_s2_cell(lat_deg: f64, lon_deg: f64, level: u8) -> Result<u64, PortError> {
    if level > MAX_LEVEL {
        return Err(PortError::ValidationError(format!(
            "Nível de resolução S2 {level} excede o limite máximo permitido ({MAX_LEVEL})"
        )));
    }
    if !(-90.0..=90.0).contains(&lat_deg) || !(-180.0..=180.0).contains(&lon_deg) {
        return Err(PortError::ValidationError(format!(
            "Coordenadas geográficas fora do domínio esférico: lat={lat_deg}, lon={lon_deg}"
        )));
    }

    let lat_rad = lat_deg * (PI / 180.0);
    let lon_rad = lon_deg * (PI / 180.0);

    let x = lat_rad.cos() * lon_rad.cos();
    let y = lat_rad.cos() * lon_rad.sin();
    let z = lat_rad.sin();

    // 1. Determina a face principal do cubo esférico
    let abs_x = x.abs();
    let abs_y = y.abs();
    let abs_z = z.abs();

    let (face, u, v) = if abs_x > abs_y && abs_x > abs_z {
        if x >= 0.0 {
            (0, y / x, z / x)
        } else {
            (3, z / x, y / x)
        }
    } else if abs_y > abs_z {
        if y >= 0.0 {
            (1, -x / y, z / y)
        } else {
            (4, z / y, -x / y)
        }
    } else if z >= 0.0 {
        (2, -x / z, -y / z)
    } else {
        (5, -y / z, -x / z)
    };

    let (i, j) = (uv_to_grid(u), uv_to_grid(v));
    let mut position = 0u64;
    let mut orientation = (face & 1) as usize;
    for bit in (0..MAX_LEVEL).rev() {
        let quadrant = (((i >> bit) & 1) << 1 | ((j >> bit) & 1)) as usize;
        let step = IJ_TO_POSITION[orientation][quadrant];
        position = position << 2 | step as u64;
        orientation ^= ORIENTATION_CHANGE[step];
    }

    let leaf = (face << 61) | (position << 1) | 1;
    let last_bit = 1u64 << (2 * (MAX_LEVEL - level));
    Ok((leaf & last_bit.wrapping_neg()) | last_bit)
}

/// Posição na curva de Hilbert de cada quadrante `(i, j)`, por orientação.
const IJ_TO_POSITION: [[usize; 4]; 4] = [[0, 1, 3, 2], [0, 3, 1, 2], [2, 3, 1, 0], [2, 1, 3, 0]];
/// Quadrante `(i, j)` de cada posição na curva de Hilbert, por orientação.
const POSITION_TO_IJ: [[u64; 4]; 4] = [[0, 1, 3, 2], [0, 2, 3, 1], [3, 2, 0, 1], [3, 1, 0, 2]];
/// Mudança de orientação ao descer por cada posição: troca de eixos (1) e inversão (2).
const ORIENTATION_CHANGE: [usize; 4] = [1, 0, 0, 3];

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn uv_to_grid(u: f64) -> u64 {
    let s = if u >= 0.0 {
        0.5 * (1.0 + 3.0 * u).sqrt()
    } else {
        1.0 - 0.5 * (1.0 - 3.0 * u).sqrt()
    };
    let cells = 1u64 << MAX_LEVEL;
    (s * cells as f64).clamp(0.0, (cells - 1) as f64) as u64
}

fn st_to_uv(s: f64) -> f64 {
    if s >= 0.5 {
        (4.0 * s * s - 1.0) / 3.0
    } else {
        (1.0 - 4.0 * (1.0 - s) * (1.0 - s)) / 3.0
    }
}

/// Centro da célula S2, em graus: `(latitude, longitude)`.
pub fn s2_cell_to_coord(cell_id: u64) -> Result<(f64, f64), PortError> {
    let face = cell_id >> 61;
    let trailing = cell_id.trailing_zeros();
    if face > 5 || trailing > 60 || !trailing.is_multiple_of(2) {
        return Err(PortError::ValidationError(format!(
            "Identificador de célula S2 inválido: {cell_id}"
        )));
    }

    let level = u32::from(MAX_LEVEL) - trailing / 2;
    let (mut i, mut j) = (0u64, 0u64);
    let mut orientation = (face & 1) as usize;
    for depth in 0..level {
        let step = ((cell_id >> (59 - 2 * depth)) & 3) as usize;
        let quadrant = POSITION_TO_IJ[orientation][step];
        i = i << 1 | quadrant >> 1;
        j = j << 1 | quadrant & 1;
        orientation ^= ORIENTATION_CHANGE[step];
    }
    let cells = (1u64 << level) as f64;
    let u = st_to_uv((i as f64 + 0.5) / cells);
    let v = st_to_uv((j as f64 + 0.5) / cells);

    let (x, y, z) = match face {
        0 => (1.0, u, v),
        1 => (-u, 1.0, v),
        2 => (-u, -v, 1.0),
        3 => (-1.0, -v, -u),
        4 => (v, -1.0, -u),
        _ => (v, u, -1.0),
    };
    Ok((z.atan2(x.hypot(y)).to_degrees(), y.atan2(x).to_degrees()))
}

/// Anexa uma coluna colunar `s2_cell_id` em um lote Arrow existente a partir de colunas de latitude e longitude.
pub fn append_s2_column(
    batch: &RecordBatch,
    lat_column_name: &str,
    lon_column_name: &str,
    level: u8,
) -> Result<RecordBatch, PortError> {
    let lat_col = batch.column_by_name(lat_column_name).ok_or_else(|| {
        PortError::ValidationError(format!(
            "Coluna de latitude '{lat_column_name}' não encontrada no lote"
        ))
    })?;
    let lon_col = batch.column_by_name(lon_column_name).ok_or_else(|| {
        PortError::ValidationError(format!(
            "Coluna de longitude '{lon_column_name}' não encontrada no lote"
        ))
    })?;

    if lat_col.data_type() != &DataType::Float64 || lon_col.data_type() != &DataType::Float64 {
        return Err(PortError::ValidationError(
            "Colunas de latitude e longitude devem ser Float64 para indexação S2".into(),
        ));
    }

    let lats = lat_col.as_primitive::<arrow::datatypes::Float64Type>();
    let lons = lon_col.as_primitive::<arrow::datatypes::Float64Type>();

    let mut s2_cells = Vec::with_capacity(batch.num_rows());
    for idx in 0..batch.num_rows() {
        if lats.is_valid(idx) && lons.is_valid(idx) {
            let cell = coord_to_s2_cell(lats.value(idx), lons.value(idx), level)?;
            s2_cells.push(Some(cell));
        } else {
            s2_cells.push(None);
        }
    }

    let mut new_fields: Vec<Arc<Field>> = batch.schema().fields().to_vec();
    let col_name = format!("s2_index_level{level}");
    new_fields.push(Arc::new(Field::new(col_name, DataType::UInt64, true)));

    let mut new_columns: Vec<Arc<dyn Array>> = batch.columns().to_vec();
    new_columns.push(Arc::new(UInt64Array::from(s2_cells)));

    let new_schema = Arc::new(Schema::new(new_fields));
    RecordBatch::try_new(new_schema, new_columns)
        .map_err(|e| PortError::TransformationError(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow::array::Float64Array;

    #[test]
    fn test_coord_to_s2_cell_sao_paulo() {
        // Praça da Sé, São Paulo: -23.55052, -46.633308
        let cell = coord_to_s2_cell(-23.55052, -46.633308, 13).unwrap();
        assert_ne!(cell, 0);

        let (lat, lon) = s2_cell_to_coord(cell).unwrap();
        assert!((lat - (-23.55)).abs() < 0.2);
        assert!((lon - (-46.63)).abs() < 0.2);
    }

    #[test]
    fn test_coord_to_s2_cell_brasilia() {
        // Congresso Nacional, Brasília: -15.799722, -47.864167
        let cell = coord_to_s2_cell(-15.799722, -47.864167, 10).unwrap();
        assert_ne!(cell, 0);

        let (lat, lon) = s2_cell_to_coord(cell).unwrap();
        assert!((lat - (-15.8)).abs() < 0.5);
        assert!((lon - (-47.86)).abs() < 0.5);
    }

    #[test]
    fn test_cells_match_an_independent_library() {
        // Gerado com s2sphere 0.2.5, porte em Python da biblioteca original do Google
        let expected = include_str!("../../../tests/fixtures/referencia/s2_cells_s2sphere.csv");
        let mut checked = 0;
        for line in expected.lines().skip(1) {
            let f: Vec<&str> = line.split(',').collect();
            let number = |k: usize| f[k].parse::<f64>().unwrap();
            let id: u64 = f[3].parse().unwrap();
            let level = f[2].parse().unwrap();
            assert_eq!(
                coord_to_s2_cell(number(0), number(1), level).unwrap(),
                id,
                "{line}"
            );
            let (lat, lon) = s2_cell_to_coord(id).unwrap();
            assert!((lat - number(4)).abs() < 1e-6, "{line}: {lat}");
            let gap = (lon - number(5)).abs();
            assert!(
                gap.min(360.0 - gap) < 1e-6 || lat.abs() > 89.999,
                "{line}: {lon}"
            );
            checked += 1;
        }
        assert_eq!(checked, 300);
        for invalid in [0, 2, u64::MAX, 7 << 61 | 1] {
            assert!(s2_cell_to_coord(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn test_append_s2_column_arrow() {
        let schema = Arc::new(Schema::new(vec![
            Field::new("lat", DataType::Float64, false),
            Field::new("lon", DataType::Float64, false),
        ]));
        let lats = Arc::new(Float64Array::from(vec![-23.55, -15.8]));
        let lons = Arc::new(Float64Array::from(vec![-46.63, -47.86]));
        let batch = RecordBatch::try_new(schema, vec![lats, lons]).unwrap();

        let enriched = append_s2_column(&batch, "lat", "lon", 10).unwrap();
        assert_eq!(enriched.num_columns(), 3);
        assert_eq!(enriched.schema().field(2).name(), "s2_index_level10");
    }
}
