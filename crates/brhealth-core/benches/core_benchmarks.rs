// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Suíte de Micro-benchmarks de Alto Desempenho com Criterion.
//!
//! Avalia a performance dos módulos críticos de CPU do motor BRHealth:
//! - Cálculo de Dígito Verificador IBGE (Luhn Módulo 10).
//! - Indexação Espacial Hexagonal Uber H3.
//! - Classificação e Enriquecimento Analítico de CSAP (Portaria 221/2008).
//! - Descompressão nativa DATASUS Blast PKWARE DCL e decodificação DBF CP1252 → Arrow `RecordBatch`.
//! - Validadores em lote (IBGE Luhn + CNS Módulo 11 + TUSS 8 dígitos, $N = 10.000$).
//! - Classificação CSAP + Intervalo de Confiança 95% de Poisson/Byar ($N = 10.000$).
//! - Psicometria de pesquisas primárias TCC/TCP (Alfa de Cronbach + Spearman $\rho$, $N = 100, k = 15$).
//! - Serialização HL7 FHIR R4 / RNDS (`Patient` + `Condition`).

use std::fs;
use std::hint::black_box;
use std::path::PathBuf;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};

use brhealth_core::decoders::DbcDecompressor;
use brhealth_core::decoders::blast::BlastDecompressor;
use brhealth_core::decoders::dbf::DbfDecoder;
use brhealth_core::domain::analytics::csap::classify_cid10;
use brhealth_core::domain::analytics::guardrails::compute_poisson_rate_ci95;
use brhealth_core::domain::analytics::survey::{compute_cronbach_alpha, compute_spearman_rho};
use brhealth_core::domain::spatial::coord_to_h3_index;
use brhealth_core::domain::transforms::fhir::{FhirCondition, FhirPatient};
use brhealth_core::domain::transforms::ibge::{calculate_ibge_dv, validate_ibge_code};
use brhealth_core::domain::transforms::supplementary::validate_tuss_code;
use brhealth_core::domain::transforms::validators::validate_cns;

fn bench_ibge_dv(c: &mut Criterion) {
    let mut group = c.benchmark_group("ibge_transforms");
    group.bench_function("calculate_ibge_dv_sao_paulo", |b| {
        b.iter(|| calculate_ibge_dv(black_box("355030")))
    });
    group.finish();
}

fn bench_h3_indexing(c: &mut Criterion) {
    let mut group = c.benchmark_group("spatial_h3");
    group.bench_function("coord_to_h3_res8", |b| {
        b.iter(|| coord_to_h3_index(black_box(-23.55052), black_box(-46.633308), black_box(8)))
    });
    group.finish();
}

fn bench_csap_classification(c: &mut Criterion) {
    let mut group = c.benchmark_group("csap_analytics");
    let cids = ["J450", "I10", "E119", "A09", "S060", "N390", "K250", "C500"];
    group.bench_function("classify_cid10_batch", |b| {
        b.iter(|| {
            for cid in &cids {
                let _ = classify_cid10(black_box(cid));
            }
        })
    });
    group.finish();
}

fn bench_blast_noop(c: &mut Criterion) {
    let decompressor = BlastDecompressor::default();
    let mut group = c.benchmark_group("blast_decoder");
    // Header PKWARE DCL válido com stream vazio
    let empty_stream = [0u8, 4u8, 0u8];
    group.bench_function("blast_empty_stream", |b| {
        b.iter(|| {
            let _ = decompressor.decompress(black_box(&empty_stream));
        })
    });
    group.finish();
}

/// Descompressão real de arquivo `.dbc` do DATASUS (SIM Acre 2022, 4.159 registros)
/// e decodificação completa DBF CP1252 para Apache Arrow `RecordBatch`.
fn bench_dbc_blast_and_dbf_cp1252(c: &mut Criterion) {
    let mut fixture_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    fixture_path.push("tests/fixtures/doac2022.dbc");

    let Ok(compressed_bytes) = fs::read(&fixture_path) else {
        eprintln!(
            "Fixture doac2022.dbc não encontrada em {}; pulando bench_dbc_blast_and_dbf_cp1252.",
            fixture_path.display()
        );
        return;
    };

    let dbc_decompressor =
        DbcDecompressor::new().expect("Falha ao inicializar DbcDecompressor no benchmark");
    let dbf_decoder = DbfDecoder::new();
    let dbf_bytes = dbc_decompressor
        .decompress_dbc(&compressed_bytes)
        .expect("Falha ao descomprimir fixture doac2022.dbc no setup do benchmark");

    let mut group = c.benchmark_group("dbc_blast_and_dbf_cp1252");

    group.throughput(Throughput::Bytes(compressed_bytes.len() as u64));
    group.bench_function("dbc_blast_decompress_doac2022", |b| {
        b.iter(|| {
            let out = dbc_decompressor
                .decompress_dbc(black_box(&compressed_bytes))
                .expect("Descompressão DBC deve suceder");
            black_box(out)
        })
    });

    group.throughput(Throughput::Bytes(dbf_bytes.len() as u64));
    group.bench_function("dbf_cp1252_to_arrow_doac2022", |b| {
        b.iter(|| {
            let batch = dbf_decoder
                .decode_to_record_batch(black_box(&dbf_bytes))
                .expect("Decodificação DBF CP1252 → Arrow deve suceder");
            black_box(batch)
        })
    });

    group.throughput(Throughput::Bytes(compressed_bytes.len() as u64));
    group.bench_function("dbc_end_to_end_arrow_doac2022", |b| {
        b.iter(|| {
            let dbf = dbc_decompressor
                .decompress_dbc(black_box(&compressed_bytes))
                .expect("Descompressão DBC deve suceder");
            let batch = dbf_decoder
                .decode_to_record_batch(&dbf)
                .expect("Decodificação DBF → Arrow deve suceder");
            black_box(batch)
        })
    });

    group.finish();
}

/// Validação em lote de 10.000 identificadores brasileiros de saúde:
/// IBGE 7 dígitos (Luhn Módulo 10) + CNS 15 dígitos (Módulo 11) + TUSS 8 dígitos.
fn bench_validators_batch(c: &mut Criterion) {
    const BATCH_SIZE: usize = 10_000;

    let ibge_seeds = [
        "3550308", "3304557", "5300108", "2927408", "4106902", "2304400", "1302603", "4314902",
    ];
    let cns_seeds = [
        "100000000000007",
        "200000000030018",
        "700000000000005",
        "800000000000001",
    ];
    let tuss_seeds = [
        "10101012",
        "20104090",
        "30715016",
        "40304361",
        "50000470",
        "60023104",
        "81000030",
        "4.03.04.36-1",
    ];

    let ibge_codes: Vec<&str> = (0..BATCH_SIZE)
        .map(|i| ibge_seeds[i % ibge_seeds.len()])
        .collect();
    let cns_codes: Vec<&str> = (0..BATCH_SIZE)
        .map(|i| cns_seeds[i % cns_seeds.len()])
        .collect();
    let tuss_codes: Vec<&str> = (0..BATCH_SIZE)
        .map(|i| tuss_seeds[i % tuss_seeds.len()])
        .collect();

    let mut group = c.benchmark_group("validators_batch_10k");
    group.throughput(Throughput::Elements(BATCH_SIZE as u64));

    group.bench_function("ibge_luhn_10k", |b| {
        b.iter(|| {
            let mut valid = 0usize;
            for &code in &ibge_codes {
                if validate_ibge_code(black_box(code)) {
                    valid += 1;
                }
            }
            black_box(valid)
        })
    });

    group.bench_function("cns_mod11_10k", |b| {
        b.iter(|| {
            let mut valid = 0usize;
            for &code in &cns_codes {
                if validate_cns(black_box(code)).is_ok() {
                    valid += 1;
                }
            }
            black_box(valid)
        })
    });

    group.bench_function("tuss_8digit_10k", |b| {
        b.iter(|| {
            let mut valid = 0usize;
            for &code in &tuss_codes {
                if validate_tuss_code(black_box(code)).is_ok() {
                    valid += 1;
                }
            }
            black_box(valid)
        })
    });

    group.bench_function("combined_ibge_cns_tuss_10k", |b| {
        b.iter(|| {
            let mut valid = 0usize;
            for i in 0..BATCH_SIZE {
                if validate_ibge_code(black_box(ibge_codes[i]))
                    && validate_cns(black_box(cns_codes[i])).is_ok()
                    && validate_tuss_code(black_box(tuss_codes[i])).is_ok()
                {
                    valid += 1;
                }
            }
            black_box(valid)
        })
    });

    group.finish();
}

/// Classificação CSAP (Portaria MS/SAS 221/2008) + Intervalo de Confiança de 95%
/// de Poisson/Byar sobre 10.000 diagnósticos epidemiológicos.
fn bench_csap_and_byar_ci95(c: &mut Criterion) {
    const DIAG_COUNT: usize = 10_000;

    let cid_pool = [
        "J450", "I10", "E119", "A09", "S060", "N390", "K250", "C500", "I500", "J189", "G400",
        "L039", "O230", "I209", "D509", "M545",
    ];
    let diagnoses: Vec<&str> = (0..DIAG_COUNT)
        .map(|i| cid_pool[i % cid_pool.len()])
        .collect();

    let mut group = c.benchmark_group("csap_and_byar_ci95_10k");
    group.throughput(Throughput::Elements(DIAG_COUNT as u64));

    group.bench_function("classify_10k_and_byar_group_rates", |b| {
        b.iter(|| {
            let mut group_counts = [0u64; 20];
            for &cid in &diagnoses {
                if let Some(csap_group) = classify_cid10(black_box(cid)) {
                    group_counts[usize::from(csap_group.id())] += 1;
                }
            }

            let mut total_rate = 0.0_f64;
            for &events in &group_counts[1..=19] {
                if let Ok(ci) = compute_poisson_rate_ci95(
                    black_box(events),
                    black_box(500_000),
                    black_box(100_000.0),
                ) {
                    total_rate += ci.rate + ci.lower_95 + ci.upper_95;
                }
            }
            black_box(total_rate)
        })
    });

    group.bench_function("byar_poisson_ci95_10k_strata", |b| {
        b.iter(|| {
            let mut acc = 0.0_f64;
            for i in 0..DIAG_COUNT {
                let events = (i as u64) % 250;
                let pop = 50_000 + ((i as u64) % 10) * 10_000;
                if let Ok(ci) = compute_poisson_rate_ci95(
                    black_box(events),
                    black_box(pop),
                    black_box(100_000.0),
                ) {
                    acc += ci.upper_95 - ci.lower_95;
                }
            }
            black_box(acc)
        })
    });

    group.finish();
}

/// Psicometria de pesquisa primária em saúde coletiva (TCC / Teoria do Comportamento Planejado):
/// Alfa de Cronbach ($\alpha$) + Correlação por postos de Spearman ($\rho$) em matriz Likert
/// determinística com $N = 100$ respondentes e $k = 15$ itens.
fn bench_survey_cronbach_spearman(c: &mut Criterion) {
    const N: usize = 100;
    const K: usize = 15;

    // Matriz Likert 1..=5 determinística representando 3 construtos TCP (5 itens cada)
    let mut items: Vec<Vec<f64>> = Vec::with_capacity(K);
    for item_idx in 0..K {
        let mut col = Vec::with_capacity(N);
        for resp_idx in 0..N {
            // Fator latente do respondente + variação controlada por item (com empates realistas)
            let latent = (resp_idx % 5) as f64 + 1.0;
            let perturbation = if (resp_idx + item_idx) % 7 == 0 {
                1.0
            } else if (resp_idx + item_idx) % 11 == 0 {
                -1.0
            } else {
                0.0
            };
            let score = (latent + perturbation).clamp(1.0, 5.0);
            col.push(score);
        }
        items.push(col);
    }

    // Escores compostos de Atitude (itens 0..5) vs. Intenção Comportamental (itens 10..15)
    let attitude_score: Vec<f64> = (0..N)
        .map(|r| (0..5).map(|k| items[k][r]).sum::<f64>() / 5.0)
        .collect();
    let intention_score: Vec<f64> = (0..N)
        .map(|r| (10..15).map(|k| items[k][r]).sum::<f64>() / 5.0)
        .collect();

    let mut group = c.benchmark_group("survey_psychometrics_n100_k15");

    group.bench_function("cronbach_alpha_n100_k15", |b| {
        b.iter(|| {
            let res = compute_cronbach_alpha(black_box(&items))
                .expect("Alfa de Cronbach deve suceder em matriz Likert válida");
            black_box(res.alpha)
        })
    });

    group.bench_function("spearman_rho_n100_tied_likert", |b| {
        b.iter(|| {
            let rho = compute_spearman_rho(black_box(&attitude_score), black_box(&intention_score))
                .expect("Spearman rho deve suceder em escores TCP válidos");
            black_box(rho)
        })
    });

    group.bench_function("cronbach_and_spearman_tcp_pipeline", |b| {
        b.iter(|| {
            let alpha =
                compute_cronbach_alpha(black_box(&items)).expect("Alfa de Cronbach deve suceder");
            let rho = compute_spearman_rho(black_box(&attitude_score), black_box(&intention_score))
                .expect("Spearman rho deve suceder");
            black_box((alpha.alpha, rho))
        })
    });

    group.finish();
}

/// Validação e serialização JSON de recursos canônicos **HL7 FHIR R4 / RNDS**
/// (`BRIndividuo-1.0` `Patient` + `BRDiagnosticoAvaliado` `Condition` com extensão CSAP).
fn bench_fhir_rnds_serialization(c: &mut Criterion) {
    let mut group = c.benchmark_group("fhir_rnds_r4");

    group.bench_function("patient_and_condition_validate_serialize", |b| {
        b.iter(|| {
            let patient = FhirPatient::new(
                black_box("100000000000007"),
                black_box("355030"),
                black_box(Some("female")),
                black_box(Some("1990-05-15")),
            )
            .expect("FhirPatient válido");
            let patient_json = patient
                .to_fhir_json()
                .expect("Serialização FhirPatient deve suceder");

            let condition = FhirCondition::new(
                black_box("J45.0"),
                black_box(Some("100000000000007")),
                black_box(Some("2025-03-10")),
            )
            .expect("FhirCondition válida");
            let condition_json = condition
                .to_fhir_json()
                .expect("Serialização FhirCondition deve suceder");

            black_box((patient_json, condition_json))
        })
    });

    group.finish();
}

criterion_group!(
    benches,
    bench_ibge_dv,
    bench_h3_indexing,
    bench_csap_classification,
    bench_blast_noop,
    bench_dbc_blast_and_dbf_cp1252,
    bench_validators_batch,
    bench_csap_and_byar_ci95,
    bench_survey_cronbach_spearman,
    bench_fhir_rnds_serialization
);
criterion_main!(benches);
