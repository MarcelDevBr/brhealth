// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

pub mod fhir;
pub mod ibge;
pub mod municipalities;
pub mod ontology;
pub mod pharmacy;
pub mod pipeline;
pub mod sigtap;
pub mod supplementary;
pub mod validators;

pub use ontology::{BiologicalSex, Icd10Chapter, Icd10Code, MedicalOntologyHarmonizer};
pub use pharmacy::{PharmacyHarmonizer, StandardDrugConcept};
pub use pipeline::{
    BatchTransformationStep, CsapEnrichmentStep, CustomTransformationStep, H3SpatialIndexingStep,
    IbgeHarmonizationStep, TransformationPipeline,
};
pub use sigtap::{SigtapCode, is_amputation_procedure, is_dialysis_procedure, parse_sigtap_code};
pub use validators::{
    CnsType, VALID_BRAZILIAN_UFS, extract_cbo_family, extract_cbo_large_group, is_valid_uf,
    validate_cbo, validate_cnes, validate_cns, validate_coren, validate_crm,
};
