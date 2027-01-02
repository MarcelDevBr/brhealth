// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

use arrow::datatypes::{DataType, Field, Schema, TimeUnit};
use std::sync::Arc;

pub struct CanonicalSchemas;

impl CanonicalSchemas {
    /// Schema Canônico para Estatísticas Vitais de Mortalidade (SIM, CDC Wonder, WHO)
    pub fn canonical_mortality_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("record_id", DataType::Utf8, true),
            Field::new("country_iso3", DataType::Utf8, false),
            Field::new("jurisdiction_code", DataType::Utf8, true),
            Field::new("h3_index_res8", DataType::UInt64, true),
            Field::new("event_date", DataType::Date32, true),
            Field::new("underlying_cause_icd10", DataType::Utf8, true),
            Field::new("underlying_cause_icd11", DataType::Utf8, true),
            Field::new("age_years", DataType::UInt16, true),
            Field::new("sex", DataType::Utf8, true),
            Field::new("race_ethnicity", DataType::Utf8, true),
            Field::new("maternal_death", DataType::Boolean, true),
        ]))
    }

    /// Schema Canônico para Morbidade Hospitalar (SIHSUS RD/AIH)
    pub fn canonical_hospital_morbidity_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("record_id", DataType::Utf8, true),
            Field::new("municipality_residence", DataType::Utf8, true),
            Field::new("municipality_hospital", DataType::Utf8, true),
            Field::new("admission_date", DataType::Date32, true),
            Field::new("discharge_date", DataType::Date32, true),
            Field::new("length_of_stay_days", DataType::UInt16, true),
            Field::new("main_diagnosis_icd10", DataType::Utf8, true),
            Field::new("secondary_diagnosis_icd10", DataType::Utf8, true),
            Field::new("procedure_sigtap", DataType::Utf8, true),
            Field::new("total_paid_amount", DataType::Float64, true),
            Field::new("icu_days", DataType::UInt16, true),
            Field::new("death_outcome", DataType::Boolean, true),
            Field::new("is_csap", DataType::Boolean, true),
            Field::new("aih_type", DataType::Utf8, true),
            Field::new("sex", DataType::Utf8, true),
            Field::new("age_years", DataType::UInt16, true),
            Field::new("race_ethnicity", DataType::Utf8, true),
        ]))
    }

    /// Schema Canônico para Estatísticas Vitais de Nascidos Vivos (SINASC)
    pub fn canonical_birth_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("record_id", DataType::Utf8, true),
            Field::new("country_iso3", DataType::Utf8, false),
            Field::new("jurisdiction_code", DataType::Utf8, true),
            Field::new("h3_index_res8", DataType::UInt64, true),
            Field::new("birth_date", DataType::Date32, true),
            Field::new("birth_weight_grams", DataType::UInt16, true),
            Field::new("gestational_weeks", DataType::UInt8, true),
            Field::new("apgar_1min", DataType::UInt8, true),
            Field::new("apgar_5min", DataType::UInt8, true),
            Field::new("sex", DataType::Utf8, true),
            Field::new("race_ethnicity", DataType::Utf8, true),
            Field::new("mother_age_years", DataType::UInt8, true),
            Field::new("delivery_type", DataType::Utf8, true),
            Field::new("congenital_anomaly", DataType::Boolean, true),
        ]))
    }

    /// Schema Canônico para Reanálise Climática e Meteorologia (INMET / ERA5)
    pub fn canonical_climate_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("station_or_grid_id", DataType::Utf8, false),
            Field::new(
                "timestamp_utc",
                DataType::Timestamp(TimeUnit::Second, Some("UTC".into())),
                true,
            ),
            Field::new("latitude", DataType::Float64, true),
            Field::new("longitude", DataType::Float64, true),
            Field::new("h3_index_res7", DataType::UInt64, true),
            Field::new("temperature_mean_c", DataType::Float32, true),
            Field::new("temperature_max_c", DataType::Float32, true),
            Field::new("temperature_min_c", DataType::Float32, true),
            Field::new("relative_humidity_percent", DataType::Float32, true),
            Field::new("precipitation_total_mm", DataType::Float32, true),
            Field::new("solar_radiation_kj_m2", DataType::Float32, true),
        ]))
    }

    /// Schema Canônico para Doenças e Agravos de Notificação (SINAN)
    pub fn canonical_notifiable_disease_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("notification_id", DataType::Utf8, true),
            Field::new("disease_code", DataType::Utf8, true),
            Field::new("notification_date", DataType::Date32, true),
            Field::new("symptom_onset_date", DataType::Date32, true),
            Field::new("patient_municipality", DataType::Utf8, true),
            Field::new("notification_municipality", DataType::Utf8, true),
            Field::new("h3_index_res8", DataType::UInt64, true),
            Field::new("age_years", DataType::UInt16, true),
            Field::new("sex", DataType::Utf8, true),
            Field::new("diagnostic_criterion", DataType::Utf8, true),
            Field::new("case_classification", DataType::Utf8, true),
            Field::new("closure_outcome", DataType::Utf8, true),
        ]))
    }

    /// Schema Canônico para Produção Ambulatorial do SUS (SIASUS BPA/APAC)
    pub fn canonical_ambulatory_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("record_id", DataType::Utf8, true),
            Field::new("patient_municipality", DataType::Utf8, true),
            Field::new("facility_cnes", DataType::Utf8, true),
            Field::new("facility_municipality", DataType::Utf8, true),
            Field::new("procedure_sigtap", DataType::Utf8, true),
            Field::new("service_date", DataType::Date32, true),
            Field::new("main_diagnosis_icd10", DataType::Utf8, true),
            // Apresentada pelo prestador; o valor pago corresponde a `quantity_approved`
            Field::new("quantity_produced", DataType::UInt32, true),
            Field::new("total_paid_amount", DataType::Float64, true),
            Field::new("patient_sex", DataType::Utf8, true),
            Field::new("patient_age_years", DataType::UInt16, true),
            Field::new("quantity_approved", DataType::UInt32, true),
        ]))
    }

    /// Schema Canônico para Estabelecimentos de Saúde e Infraestrutura (CNES)
    pub fn canonical_health_facility_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("cnes_id", DataType::Utf8, true),
            Field::new("facility_name", DataType::Utf8, true),
            Field::new("jurisdiction_code", DataType::Utf8, true),
            Field::new("h3_index_res8", DataType::UInt64, true),
            Field::new("management_type", DataType::Utf8, true),
            Field::new("facility_type_code", DataType::Utf8, true),
            Field::new("has_emergency_care", DataType::Boolean, true),
            Field::new("total_surgical_beds", DataType::UInt16, true),
            Field::new("total_clinical_beds", DataType::UInt16, true),
            // Leitos de internação: sem os complementares (UTI e cuidados intermediários)
            Field::new("total_inpatient_beds", DataType::UInt16, true),
            Field::new("total_inpatient_beds_sus", DataType::UInt16, true),
            Field::new("total_icu_beds_sus", DataType::UInt16, true),
            Field::new("total_icu_beds_non_sus", DataType::UInt16, true),
            Field::new("competence_year_month", DataType::Utf8, true),
        ]))
    }

    /// Schema Canônico para Vigilância Imunológica e Vacinas (SI-PNI / RNDS)
    pub fn canonical_immunization_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("vaccination_event_id", DataType::Utf8, true),
            Field::new("vaccine_code", DataType::Utf8, true),
            Field::new("vaccine_name", DataType::Utf8, true),
            Field::new("dose_order", DataType::Utf8, true),
            Field::new("vaccination_date", DataType::Date32, true),
            Field::new("patient_municipality", DataType::Utf8, true),
            Field::new("vaccination_facility_cnes", DataType::Utf8, true),
            Field::new("lot_number", DataType::Utf8, true),
            Field::new("patient_age_years", DataType::UInt8, true),
            Field::new("patient_sex", DataType::Utf8, true),
            // Dados agregados do PNI (1994–2019): cada linha soma as doses de um grupo.
            Field::new("vaccination_municipality", DataType::Utf8, true),
            Field::new("reference_period", DataType::Utf8, false), // AAAAMM, ou AAAA até 2003
            Field::new("age_group_code", DataType::Utf8, true),
            Field::new("doses_applied", DataType::UInt32, true),
        ]))
    }

    /// Schema Canônico para Vigilância Alimentar e Nutricional (SISVAN)
    pub fn canonical_nutritional_surveillance_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("assessment_id", DataType::Utf8, true),
            Field::new("assessment_date", DataType::Date32, true),
            Field::new("patient_municipality", DataType::Utf8, true),
            Field::new("h3_index_res8", DataType::UInt64, true),
            Field::new("age_months", DataType::UInt16, true),
            Field::new("sex", DataType::Utf8, true),
            Field::new("weight_kg", DataType::Float32, true),
            Field::new("height_cm", DataType::Float32, true),
            Field::new("bmi", DataType::Float32, true),
            Field::new("who_growth_classification", DataType::Utf8, true),
            // O SISVAN publica a idade em anos; meses só quando a origem informar.
            Field::new("age_years", DataType::UInt8, true),
            Field::new("reference_period", DataType::Utf8, true),
        ]))
    }

    /// Schema Canônico para Rastreamento e Diagnóstico de Câncer (SISCAN / SISCOLO / SISMAMA)
    pub fn canonical_cancer_screening_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("exam_id", DataType::Utf8, true),
            Field::new("cancer_type", DataType::Utf8, false), // "CERVICAL" ou "BREAST"
            Field::new("exam_date", DataType::Date32, true),
            Field::new("patient_municipality", DataType::Utf8, true),
            Field::new("patient_age_years", DataType::UInt8, true),
            Field::new("clinical_indication", DataType::Utf8, true),
            Field::new("diagnostic_result", DataType::Utf8, true),
            Field::new("biopsy_recommended", DataType::Boolean, true),
            Field::new("competence_year_month", DataType::Utf8, true),
            Field::new("exam_type", DataType::Utf8, true),
        ]))
    }

    /// Schema Canônico para Banco de Preços em Saúde e Fármacos (BPS / CMED)
    pub fn canonical_drug_price_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("purchase_id", DataType::Utf8, true),
            Field::new("procurement_date", DataType::Date32, true),
            Field::new("buyer_jurisdiction", DataType::Utf8, true),
            Field::new("active_ingredient", DataType::Utf8, true),
            Field::new("atc_code", DataType::Utf8, true),
            Field::new("dosage_form", DataType::Utf8, true),
            Field::new("quantity_purchased", DataType::UInt32, true),
            Field::new("unit_price_brl", DataType::Float64, true),
            Field::new("total_price_brl", DataType::Float64, true),
            Field::new("catmat_code", DataType::Utf8, true),
            Field::new("supply_unit", DataType::Utf8, true),
            Field::new("buyer_name", DataType::Utf8, true),
        ]))
    }

    /// Schema Canônico para Demografia Censitária (IBGE Censo)
    pub fn canonical_demographic_census_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("census_sector_id", DataType::Utf8, true),
            Field::new("municipality_code", DataType::Utf8, false),
            Field::new("census_year", DataType::UInt16, false),
            Field::new("h3_index_res8", DataType::UInt64, true),
            Field::new("total_population", DataType::UInt32, false),
            Field::new("male_population", DataType::UInt32, true),
            Field::new("female_population", DataType::UInt32, true),
            Field::new("total_private_households", DataType::UInt32, true),
            // Rendimento domiciliar per capita mensal dos moradores, em reais do ano do censo
            Field::new("mean_income_per_capita_brl", DataType::Float64, true),
            Field::new("median_income_per_capita_brl", DataType::Float64, true),
        ]))
    }

    /// Schema Canônico da População Residente por Município, Sexo e Idade (POPSVS)
    #[must_use]
    pub fn canonical_resident_population_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("municipality_code", DataType::Utf8, false),
            Field::new("year", DataType::UInt16, false),
            Field::new("sex", DataType::Utf8, false),
            // 80 reúne 80 anos ou mais
            Field::new("age_years", DataType::UInt16, false),
            Field::new("population", DataType::UInt32, false),
        ]))
    }

    /// Schema da tabela por município e ano de [`crate::domain::analytics::municipal`]
    #[must_use]
    pub fn municipal_table_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("municipality_code", DataType::Utf8, false),
            Field::new("municipality_name", DataType::Utf8, true),
            Field::new("state_uf", DataType::Utf8, true),
            Field::new("year", DataType::UInt16, false),
            Field::new("population", DataType::UInt64, false),
            Field::new("admissions", DataType::UInt64, false),
            Field::new("csap_admissions", DataType::UInt64, false),
            Field::new("csap_rate_10k", DataType::Float64, false),
            Field::new("csap_rate_ci_low", DataType::Float64, false),
            Field::new("csap_rate_ci_high", DataType::Float64, false),
            // Pelas taxas da UF em cada sexo e faixa de idade
            Field::new("csap_expected", DataType::Float64, false),
            Field::new("csap_ratio", DataType::Float64, true),
            Field::new("csap_ratio_ci_low", DataType::Float64, true),
            Field::new("csap_ratio_ci_high", DataType::Float64, true),
            Field::new("hospital_deaths", DataType::UInt64, false),
            Field::new("length_of_stay_days", DataType::UInt64, false),
            Field::new("total_paid_amount", DataType::Float64, false),
            // Médias dos meses publicados. A da ESF vai até 2020; a da APS começa em 2021
            Field::new("esf_coverage_percent", DataType::Float64, true),
            Field::new("aps_coverage_percent", DataType::Float64, true),
            Field::new("coverage_months", DataType::UInt8, false),
            // Médias dos 12 meses, pelo município do hospital. Internação exclui a UTI
            Field::new("inpatient_beds", DataType::Float64, true),
            Field::new("inpatient_beds_sus", DataType::Float64, true),
            Field::new("icu_beds", DataType::Float64, true),
            Field::new("icu_beds_sus", DataType::Float64, true),
            Field::new("inpatient_beds_sus_per_1k", DataType::Float64, true),
            // Do Censo indicado em income_year, em reais daquele ano
            Field::new("mean_income_per_capita_brl", DataType::Float64, true),
            Field::new("median_income_per_capita_brl", DataType::Float64, true),
            Field::new("income_year", DataType::UInt16, true),
        ]))
    }

    /// Schema Canônico para Condições Socioeconômicas Amostrais (IBGE PNAD Contínua)
    pub fn canonical_socioeconomic_pnad_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("survey_id", DataType::Utf8, false),
            Field::new("survey_year", DataType::UInt16, false),
            Field::new("survey_quarter", DataType::UInt8, false),
            Field::new("state_code", DataType::Utf8, false),
            Field::new("sample_weight", DataType::Float64, true),
            Field::new("head_of_household_sex", DataType::Utf8, true),
            Field::new("per_capita_household_income", DataType::Float64, true),
            Field::new("has_private_health_insurance", DataType::Boolean, true),
            Field::new("education_level_years", DataType::UInt8, true),
            // Rendimento habitual de todos os trabalhos. Não inclui aposentadoria nem benefícios.
            Field::new("per_capita_labor_income", DataType::Float64, true),
        ]))
    }

    /// Schema Canônico para Vulnerabilidade Social (CadÚnico / MDS)
    pub fn canonical_social_vulnerability_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("family_id", DataType::Utf8, true),
            Field::new("municipality_code", DataType::Utf8, true),
            Field::new("h3_index_res8", DataType::UInt64, true),
            Field::new("is_extreme_poverty", DataType::Boolean, true),
            Field::new("receives_income_transfer", DataType::Boolean, true),
            Field::new("number_of_family_members", DataType::UInt8, true),
            Field::new("has_piped_water", DataType::Boolean, true),
            Field::new("has_sewage_network", DataType::Boolean, true),
            Field::new("has_electricity", DataType::Boolean, true),
            Field::new("reference_period", DataType::Utf8, true),
            // Totais do município no mês: o MDS não publica famílias individualmente.
            Field::new("registered_families", DataType::UInt32, true),
            Field::new("registered_people", DataType::UInt32, true),
            Field::new("families_in_poverty", DataType::UInt32, true),
            Field::new("low_income_families", DataType::UInt32, true),
        ]))
    }

    /// Schema Canônico para Focos de Calor e Fumaça (BDQueimadas / INPE)
    pub fn canonical_wildfire_smoke_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("fire_event_id", DataType::Utf8, true),
            Field::new("satellite_sensor", DataType::Utf8, true),
            Field::new(
                "detection_timestamp_utc",
                DataType::Timestamp(TimeUnit::Second, Some("UTC".into())),
                true,
            ),
            Field::new("latitude", DataType::Float64, true),
            Field::new("longitude", DataType::Float64, true),
            Field::new("h3_index_res8", DataType::UInt64, true),
            Field::new("municipality_code", DataType::Utf8, true),
            Field::new("biome_name", DataType::Utf8, true),
            Field::new("fire_radiative_power_mw", DataType::Float32, true),
            Field::new("estimated_pm25_ug_m3", DataType::Float32, true),
        ]))
    }

    /// Schema Canônico para Vigilância da Qualidade da Água (SISAGUA / SNIS)
    pub fn canonical_water_quality_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("sample_id", DataType::Utf8, true),
            Field::new("collection_date", DataType::Date32, true),
            Field::new("municipality_code", DataType::Utf8, true),
            Field::new("water_supply_system_id", DataType::Utf8, true),
            Field::new("sampling_point_type", DataType::Utf8, true),
            Field::new("total_coliforms_detected", DataType::Boolean, true),
            Field::new("escherichia_coli_detected", DataType::Boolean, true),
            Field::new("free_residual_chlorine_mg_l", DataType::Float32, true),
            Field::new("turbidity_ntu", DataType::Float32, true),
            Field::new("fluoride_mg_l", DataType::Float32, true),
        ]))
    }

    /// Schema Canônico para Indicadores Globais da Saúde (WHO GHO)
    pub fn canonical_who_indicator_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("indicator_code", DataType::Utf8, false),
            Field::new("indicator_name", DataType::Utf8, false),
            Field::new("country_iso3", DataType::Utf8, false),
            Field::new("reference_year", DataType::UInt16, false),
            Field::new("sex", DataType::Utf8, true),
            Field::new("numeric_value", DataType::Float64, false),
            Field::new("low_bound_value", DataType::Float64, true),
            Field::new("high_bound_value", DataType::Float64, true),
            Field::new("sdg_target_id", DataType::Utf8, true),
        ]))
    }

    /// Schema Canônico para Carga Global de Doenças (IHME GBD)
    pub fn canonical_global_burden_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("measure_name", DataType::Utf8, true), // "DALYs", "YLDs", "YLLs", "Deaths"
            Field::new("cause_code", DataType::Utf8, true),
            Field::new("cause_name", DataType::Utf8, true),
            Field::new("country_iso3", DataType::Utf8, true),
            Field::new("subnational_code", DataType::Utf8, true),
            Field::new("year", DataType::UInt16, false),
            Field::new("age_group_id", DataType::UInt16, true),
            Field::new("sex", DataType::Utf8, true),
            Field::new("metric_value", DataType::Float64, true),
            Field::new("metric_rate_per_100k", DataType::Float64, true),
            Field::new("location_name", DataType::Utf8, true),
            Field::new("age_group_name", DataType::Utf8, true),
            // Preenchido quando o valor é a parcela atribuída a um fator de risco, e não o total
            Field::new("risk_factor", DataType::Utf8, true),
        ]))
    }

    /// Schema Canônico para Demografia em Grade Contínua (WorldPop)
    pub fn canonical_gridded_population_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("grid_cell_id", DataType::Utf8, false),
            Field::new("country_iso3", DataType::Utf8, false),
            Field::new("h3_index_res8", DataType::UInt64, false),
            Field::new("latitude", DataType::Float64, false),
            Field::new("longitude", DataType::Float64, false),
            Field::new("year", DataType::UInt16, false),
            Field::new("estimated_population_count", DataType::Float64, false),
            Field::new("population_density_sq_km", DataType::Float64, false),
        ]))
    }

    /// Schema Canônico para Vigilância Pan-Americana de Arboviroses (PAHO / PLISA)
    pub fn canonical_panamerican_surveillance_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("report_id", DataType::Utf8, true),
            Field::new("disease_name", DataType::Utf8, true), // "Dengue", "Chikungunya", "Zika", "Oropouche"
            Field::new("country_iso3", DataType::Utf8, true),
            Field::new("subnational_iso", DataType::Utf8, true),
            Field::new("epidemiological_year", DataType::UInt16, false),
            Field::new("epidemiological_week", DataType::UInt8, true),
            Field::new("suspected_cases", DataType::UInt32, true),
            Field::new("confirmed_cases", DataType::UInt32, true),
            Field::new("severe_cases", DataType::UInt32, true),
            Field::new("deaths", DataType::UInt32, true),
            // Total sem classificação. A semana fica nula quando o país só publica mês ou ano.
            Field::new("total_cases", DataType::UInt32, true),
            Field::new("period_start", DataType::Date32, true),
            Field::new("period_end", DataType::Date32, true),
        ]))
    }

    /// Schema Canônico para Pesquisa de Orçamentos Familiares (IBGE POF)
    pub fn canonical_pof_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("household_id", DataType::Utf8, false),
            Field::new("jurisdiction_code", DataType::Utf8, true),
            Field::new("reference_year", DataType::UInt16, false),
            Field::new("total_monthly_income", DataType::Float64, true),
            Field::new("health_expenditure_total", DataType::Float64, true),
            Field::new("medication_expenditure", DataType::Float64, true),
            Field::new("health_insurance_expenditure", DataType::Float64, true),
            Field::new("catastrophic_expenditure_flag", DataType::Boolean, true),
            Field::new("sample_weight", DataType::Float64, true),
        ]))
    }

    /// Schema Canônico para Pesquisa Nacional de Saúde do Escolar (IBGE PeNSE)
    pub fn canonical_pense_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("student_id", DataType::Utf8, true),
            Field::new("school_id", DataType::Utf8, true),
            Field::new("jurisdiction_code", DataType::Utf8, true),
            Field::new("survey_year", DataType::UInt16, false),
            Field::new("age_years", DataType::UInt8, true),
            Field::new("sex", DataType::Utf8, true),
            Field::new("tobacco_use_past_30d", DataType::Boolean, true),
            Field::new("alcohol_use_past_30d", DataType::Boolean, true),
            Field::new("physical_activity_minutes_weekly", DataType::UInt16, true),
            Field::new("soda_consumption_daily", DataType::Boolean, true),
            Field::new("sample_weight", DataType::Float64, true),
            Field::new("age_group", DataType::Utf8, true),
        ]))
    }

    /// Schema Canônico para Perfil dos Municípios Brasileiros (IBGE MUNIC)
    pub fn canonical_munic_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("jurisdiction_code", DataType::Utf8, true),
            Field::new("survey_year", DataType::UInt16, false),
            Field::new("has_municipal_health_plan", DataType::Boolean, true),
            Field::new("has_municipal_health_fund", DataType::Boolean, true),
            Field::new("has_health_council", DataType::Boolean, true),
            Field::new("emergency_contingency_plan", DataType::Boolean, true),
            Field::new("primary_care_teams_count", DataType::UInt32, true),
        ]))
    }

    /// Schema Canônico para Monitoramento de Cobertura Vegetal e Desmatamento (INPE PRODES)
    pub fn canonical_prodes_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("polygon_id", DataType::Utf8, true),
            Field::new("jurisdiction_code", DataType::Utf8, true),
            Field::new("h3_index_res8", DataType::UInt64, true),
            Field::new("biome_name", DataType::Utf8, true),
            Field::new("year", DataType::UInt16, false),
            Field::new("deforested_area_sq_km", DataType::Float64, true),
            Field::new("latitude", DataType::Float64, true),
            Field::new("longitude", DataType::Float64, true),
            Field::new("detection_date", DataType::Date32, true),
        ]))
    }

    /// Schema Canônico para Atenção Primária à Saúde (SISAB / e-SUS APS)
    pub fn canonical_primary_care_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("municipality_code", DataType::Utf8, false),
            Field::new("state_uf", DataType::Utf8, true),
            Field::new("competence_year_month", DataType::Utf8, true),
            Field::new("esf_teams_count", DataType::UInt32, true),
            Field::new("eab_teams_count", DataType::UInt32, true),
            Field::new("population_covered_esf", DataType::UInt32, true),
            Field::new("esf_coverage_percent", DataType::Float32, true),
            Field::new("individual_consultations", DataType::UInt32, true),
            Field::new("home_visits", DataType::UInt32, true),
            Field::new("prenatal_consultations", DataType::UInt32, true),
            Field::new("reference_population", DataType::UInt32, true),
            // Cobertura potencial da APS (2021 em diante). Passa de 100% e não equivale à da ESF.
            Field::new("aps_coverage_percent", DataType::Float32, true),
        ]))
    }

    /// Schema Canônico para Monitoramento Global da Qualidade do Ar (OpenAQ)
    pub fn canonical_openaq_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("measurement_id", DataType::Utf8, true),
            Field::new("location_name", DataType::Utf8, true),
            Field::new("country_iso3", DataType::Utf8, true),
            Field::new("h3_index_res8", DataType::UInt64, true),
            Field::new(
                "timestamp_utc",
                DataType::Timestamp(TimeUnit::Second, Some("UTC".into())),
                true,
            ),
            Field::new("pollutant", DataType::Utf8, false), // "pm25", "pm10", "no2", "o3", "so2", "co"
            Field::new("value_micrograms_m3", DataType::Float32, true),
            Field::new("latitude", DataType::Float64, true),
            Field::new("longitude", DataType::Float64, true),
        ]))
    }
}

/// Nomes canônicos padronizados das colunas nas tabelas analíticas Arrow.
pub mod canonical_columns {
    pub const RECORD_ID: &str = "record_id";
    pub const COUNTRY_ISO3: &str = "country_iso3";
    pub const JURISDICTION_CODE: &str = "jurisdiction_code";
    pub const H3_INDEX_RES8: &str = "h3_index_res8";
    pub const EVENT_DATE: &str = "event_date";
    pub const UNDERLYING_CAUSE_ICD10: &str = "underlying_cause_icd10";
    pub const UNDERLYING_CAUSE_ICD11: &str = "underlying_cause_icd11";
    pub const AGE_YEARS: &str = "age_years";
    pub const SEX: &str = "sex";
    pub const RACE_ETHNICITY: &str = "race_ethnicity";
    pub const MATERNAL_DEATH: &str = "maternal_death";

    pub const MUNICIPALITY_RESIDENCE: &str = "municipality_residence";
    pub const MUNICIPALITY_HOSPITAL: &str = "municipality_hospital";
    pub const ADMISSION_DATE: &str = "admission_date";
    pub const DISCHARGE_DATE: &str = "discharge_date";
    pub const LENGTH_OF_STAY_DAYS: &str = "length_of_stay_days";
    pub const MAIN_DIAGNOSIS_ICD10: &str = "main_diagnosis_icd10";
    pub const SECONDARY_DIAGNOSIS_ICD10: &str = "secondary_diagnosis_icd10";
    pub const PROCEDURE_SIGTAP: &str = "procedure_sigtap";
    pub const TOTAL_PAID_AMOUNT: &str = "total_paid_amount";
    pub const ICU_DAYS: &str = "icu_days";
    pub const DEATH_OUTCOME: &str = "death_outcome";
    pub const IS_CSAP: &str = "is_csap";
    pub const AIH_TYPE: &str = "aih_type";

    pub const PATIENT_MUNICIPALITY: &str = "patient_municipality";
    pub const FACILITY_CNES: &str = "facility_cnes";
    pub const FACILITY_MUNICIPALITY: &str = "facility_municipality";
    pub const SERVICE_DATE: &str = "service_date";
    pub const QUANTITY_PRODUCED: &str = "quantity_produced";
    pub const PATIENT_SEX: &str = "patient_sex";
    pub const PATIENT_AGE_YEARS: &str = "patient_age_years";
}
