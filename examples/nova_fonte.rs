// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Como acrescentar uma fonte ao BRHealth: óbitos fetais do SIM.
//!
//! O DATASUS publica um arquivo por ano, com o país inteiro
//! (`SIM/CID10/DOFET/DOFETaa.dbc`). É o exemplo do guia `docs/EXTENDING_BRHEALTH.md`.
//!
//! ```bash
//! cargo run --release -p brhealth-core --example nova_fonte -- 2022
//! ```

use std::collections::HashMap;
use std::sync::Arc;

use arrow::array::Array;
use arrow::datatypes::{DataType, Field, Schema};
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;
use brhealth_core::application::{BRHealthApplicationService, PipelineExecutionOptions};
use brhealth_core::domain::ports::outbound::PortError;
use brhealth_core::domain::registry::SourceRegistry;
use brhealth_core::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceCategory, SourceExecutionContext,
    SourceMetadata,
};
use brhealth_core::infrastructure::state::MemorySyncState;
use brhealth_core::sources::datasus::helpers::{
    build_code_opt_col, build_date32_opt_col, build_ibge_opt_col, canonical_batch,
    ensure_supported_year, fetch_table, require_columns,
};

struct SimFetalSource;

impl SimFetalSource {
    /// Converte o arquivo bruto para o schema da fonte. Ausente na origem continua ausente.
    fn harmonize(&self, raw: &RecordBatch) -> Result<RecordBatch, PortError> {
        require_columns(raw, "SIM fetal", &["CODMUNRES", "DTOBITO", "CAUSABAS"])?;
        let n = raw.num_rows();
        canonical_batch(
            self.target_schema(),
            vec![
                build_ibge_opt_col(raw, "CODMUNRES", n),
                build_date32_opt_col(raw, "DTOBITO", n),
                build_code_opt_col(raw, &["CAUSABAS"], n),
            ],
        )
    }
}

#[async_trait]
impl HealthDataSourceSPI for SimFetalSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "exemplo.sim_fetal",
            display_name: "Óbitos fetais (SIM/DATASUS)",
            maintaining_agency: "Ministério da Saúde (Brasil)",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".to_string(),
            },
            category: SourceCategory::VitalStatistics,
            temporal_resolution: "Anual",
            spatial_resolution: "Municipal (IBGE 7 dígitos)",
            supported_years: 2020..=2025,
            requires_authentication: false,
        }
    }

    fn target_schema(&self) -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("municipality_residence", DataType::Utf8, true),
            Field::new("death_date", DataType::Date32, true),
            Field::new("underlying_cause_icd10", DataType::Utf8, true),
        ]))
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        Ok(format!(
            "ftp://ftp.datasus.gov.br/dissemin/publicos/SIM/CID10/DOFET/DOFET{:02}.dbc",
            params.year % 100
        ))
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        ensure_supported_year(&self.metadata(), params.year)?;
        let uri = self.resolve_locator(params)?;
        let raw = fetch_table(context, &uri, &["CODMUNRES", "DTOBITO", "CAUSABAS"]).await?;
        Ok(vec![self.harmonize(&raw)?])
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let year = std::env::args().nth(1).map_or(Ok(2022), |y| y.parse())?;

    let mut registry = SourceRegistry::standard();
    registry.register(SimFetalSource);
    let context = Arc::clone(BRHealthApplicationService::standard_in_memory()?.context());
    let service = BRHealthApplicationService::new(
        Arc::new(registry),
        context,
        Arc::new(MemorySyncState::new()),
    );

    let params = DataQueryParams {
        scope: GeographicScope::National {
            iso_3166_alpha3: "BRA".to_string(),
        },
        jurisdiction_code: None,
        year,
        month: None,
        extra_filters: HashMap::new(),
        as_of_snapshot: None,
    };
    let options = PipelineExecutionOptions::default();
    let result = service
        .execute_full_pipeline("exemplo.sim_fetal", &params, &options)
        .await?;

    let rows: usize = result.batches.iter().map(RecordBatch::num_rows).sum();
    let without_city: usize = result
        .batches
        .iter()
        .map(|b| b.column(0).null_count())
        .sum();
    println!("{year}: {rows} óbitos fetais, {without_city} sem município de residência");
    Ok(())
}
