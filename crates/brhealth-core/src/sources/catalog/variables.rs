// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Nome e descrição de cada coluna, em três línguas.

pub(super) fn describe_variable(
    source_id: &str,
    canonical_name: &str,
) -> (String, String, String, String) {
    match canonical_name {
        "record_id" => (
            if source_id == "datasus.sih" {
                "N_AIH"
            } else {
                "record_id"
            }
            .to_string(),
            "Identificador único do registro no lote canônico.".to_string(),
            "Unique record identifier in the canonical batch.".to_string(),
            "Identificador único del registro en el lote canónico.".to_string(),
        ),
        "country_iso3" => (
            "country_iso3".to_string(),
            "Código do país no padrão ISO 3166-1 alpha-3 (ex.: BRA).".to_string(),
            "Country code in ISO 3166-1 alpha-3 format (e.g., BRA).".to_string(),
            "Código del país en formato ISO 3166-1 alpha-3 (ej.: BRA).".to_string(),
        ),
        "jurisdiction_code" | "municipality_code" => (
            if source_id == "datasus.popsvs" {
                "COD_MUN"
            } else if source_id.starts_with("datasus.") {
                "CODMUNRES"
            } else {
                canonical_name
            }
            .to_string(),
            "Código territorial harmonizado (município IBGE 7 dígitos ou unidade administrativa)."
                .to_string(),
            "Harmonized territorial code (7-digit IBGE municipality or administrative unit)."
                .to_string(),
            "Código territorial armonizado (municipio IBGE de 7 dígitos o unidad administrativa)."
                .to_string(),
        ),
        "municipality_residence" | "patient_municipality" => (
            "MUNIC_RES".to_string(),
            "Código IBGE de 7 dígitos do município de residência do paciente.".to_string(),
            "7-digit IBGE code of the patient's municipality of residence.".to_string(),
            "Código IBGE de 7 dígitos del municipio de residencia del paciente.".to_string(),
        ),
        "municipality_hospital" | "facility_municipality" => (
            "MUNIC_MOV".to_string(),
            "Código IBGE de 7 dígitos do município do estabelecimento de atendimento.".to_string(),
            "7-digit IBGE code of the healthcare facility's municipality.".to_string(),
            "Código IBGE de 7 dígitos del municipio del establecimiento de salud.".to_string(),
        ),
        "h3_index_res8" | "h3_index_res7" => (
            canonical_name.to_string(),
            "Índice espacial hexagonal discreto Uber H3 (64 bits).".to_string(),
            "Uber H3 discrete hexagonal spatial index (64-bit).".to_string(),
            "Índice espacial hexagonal discreto Uber H3 (64 bits).".to_string(),
        ),
        "event_date" => (
            if source_id == "datasus.sim" {
                "DTOBITO"
            } else {
                "event_date"
            }
            .to_string(),
            "Data de ocorrência do evento epidemiológico.".to_string(),
            "Date of occurrence of the epidemiological event.".to_string(),
            "Fecha de ocurrencia del evento epidemiológico.".to_string(),
        ),
        "underlying_cause_icd10" => (
            "CAUSABAS".to_string(),
            "Causa básica do óbito codificada na CID-10.".to_string(),
            "Underlying cause of death coded in ICD-10.".to_string(),
            "Causa básica de defunción codificada en CIE-10.".to_string(),
        ),
        "underlying_cause_icd11" => (
            "underlying_cause_icd11".to_string(),
            "Causa básica mapeada para a classificação CID-11 da OMS.".to_string(),
            "Underlying cause mapped to WHO ICD-11 classification.".to_string(),
            "Causa básica mapeada a la clasificación CIE-11 de la OMS.".to_string(),
        ),
        "main_diagnosis_icd10" => (
            "DIAG_PRINC".to_string(),
            "Diagnóstico principal da internação/atendimento na CID-10.".to_string(),
            "Primary diagnosis of the admission/encounter in ICD-10.".to_string(),
            "Diagnóstico principal de la hospitalización/atención en CIE-10.".to_string(),
        ),
        "secondary_diagnosis_icd10" => (
            "DIAG_SECUN".to_string(),
            "Diagnóstico secundário associado na CID-10.".to_string(),
            "Associated secondary diagnosis in ICD-10.".to_string(),
            "Diagnóstico secundario asociado en CIE-10.".to_string(),
        ),
        "procedure_sigtap" => (
            "PROC_REA".to_string(),
            "Código do procedimento realizado na Tabela Unificada SIGTAP/SUS (10 dígitos)."
                .to_string(),
            "Procedure code performed according to the SUS SIGTAP table (10 digits).".to_string(),
            "Código del procedimiento realizado según la tabla SIGTAP/SUS (10 dígitos).".to_string(),
        ),
        "admission_date" => (
            "DT_INTER".to_string(),
            "Data de internação hospitalar.".to_string(),
            "Hospital admission date.".to_string(),
            "Fecha de ingreso hospitalario.".to_string(),
        ),
        "discharge_date" => (
            "DT_SAIDA".to_string(),
            "Data de alta ou saída hospitalar.".to_string(),
            "Hospital discharge date.".to_string(),
            "Fecha de egreso hospitalario.".to_string(),
        ),
        "length_of_stay_days" => (
            "DIAS_PERM".to_string(),
            "Tempo de permanência hospitalar em dias.".to_string(),
            "Hospital length of stay in days.".to_string(),
            "Estancia hospitalaria en días.".to_string(),
        ),
        "total_paid_amount" => (
            "VAL_TOT".to_string(),
            "Valor total aprovado/pago pelo SUS em Reais (BRL).".to_string(),
            "Total amount approved/paid by SUS in Brazilian Reais (BRL).".to_string(),
            "Monto total aprobado/pagado por el SUS en reales brasileños (BRL).".to_string(),
        ),
        "icu_days" => (
            "UTI_MES_TO".to_string(),
            "Total de diárias em Unidade de Terapia Intensiva (UTI).".to_string(),
            "Total Intensive Care Unit (ICU) bed-days.".to_string(),
            "Total de días en Unidad de Cuidados Intensivos (UCI).".to_string(),
        ),
        "death_outcome" => (
            "MORTE".to_string(),
            "Indicador booleano de desfecho óbito durante a internação.".to_string(),
            "Boolean indicator of in-hospital death outcome.".to_string(),
            "Indicador booleano de desenlace de defunción hospitalaria.".to_string(),
        ),
        "aih_type" => (
            "IDENT".to_string(),
            "Tipo da AIH: 1=Normal, 5=Longa permanência (continuação mensal da mesma internação). Para contar internações como o TabNet, exclua o tipo 5.".to_string(),
            "AIH type: 1=Regular, 5=Long stay (monthly continuation of the same admission). To count admissions as TabNet does, exclude type 5.".to_string(),
            "Tipo de AIH: 1=Normal, 5=Larga estancia (continuación mensual de la misma internación). Para contar internaciones como TabNet, excluya el tipo 5.".to_string(),
        ),
        "is_csap" => (
            "is_csap".to_string(),
            "Indica se o diagnóstico principal pertence à Lista Brasileira de CSAP (Portaria MS/SAS 221/2008).".to_string(),
            "Indicates whether the primary diagnosis belongs to the Brazilian ACSC/CSAP list (Ordinance 221/2008).".to_string(),
            "Indica si el diagnóstico principal pertenece a la Lista Brasileña de CSAP (Ordenanza 221/2008).".to_string(),
        ),
        "sex" | "patient_sex" => (
            "SEXO".to_string(),
            "Sexo biológico registrado (1=Masculino, 2=Feminino, 0/9=Ignorado; no SIH, feminino é 3).".to_string(),
            "Recorded biological sex (1=Male, 2=Female, 0/9=Unknown; in SIH, female is 3).".to_string(),
            "Sexo biológico registrado (1=Masculino, 2=Femenino, 0/9=Ignorado; en el SIH, femenino es 3).".to_string(),
        ),
        "race_ethnicity" => (
            "RACACOR".to_string(),
            "Raça/cor autodeclarada ou registrada segundo classificação IBGE/SUS (1 a 5, 9=Ignorado).".to_string(),
            "Self-reported or recorded race/color per IBGE/SUS classification (1 to 5, 9=Unknown).".to_string(),
            "Raza/color autodeclarada o registrada según clasificación IBGE/SUS (1 a 5, 9=Ignorado).".to_string(),
        ),
        "age_years" | "patient_age_years" => (
            "IDADE".to_string(),
            "Idade do indivíduo em anos completos.".to_string(),
            "Individual's age in completed years.".to_string(),
            "Edad del individuo en años cumplidos.".to_string(),
        ),
        "birth_date" => (
            "DTNASC".to_string(),
            "Data de nascimento do nascido vivo.".to_string(),
            "Date of birth of the live-born infant.".to_string(),
            "Fecha de nacimiento del nacido vivo.".to_string(),
        ),
        "birth_weight_grams" => (
            "PESO".to_string(),
            "Peso ao nascer em gramas.".to_string(),
            "Birth weight in grams.".to_string(),
            "Peso al nacer en gramos.".to_string(),
        ),
        "gestational_weeks" => (
            "SEMAGESTAC".to_string(),
            "Idade gestacional em semanas completas.".to_string(),
            "Gestational age in completed weeks.".to_string(),
            "Edad gestacional en semanas completas.".to_string(),
        ),
        "closure_outcome" => (
            "EVOLUCAO".to_string(),
            "Evolução/desfecho do caso notificado (1=Cura, 2=Óbito pelo agravo, 3=Óbito outras causas, 9=Ignorado).".to_string(),
            "Notified case outcome (1=Cure, 2=Death due to condition, 3=Death other causes, 9=Unknown).".to_string(),
            "Evolución/desenlace del caso notificado (1=Curación, 2=Defunción por evento, 3=Otras causas, 9=Ignorado).".to_string(),
        ),
        "cnes_id" | "facility_cnes" => (
            "CNES".to_string(),
            "Código identificador único do estabelecimento no CNES (7 dígitos).".to_string(),
            "Unique healthcare facility identifier in CNES (7 digits).".to_string(),
            "Código identificador único del establecimiento en el CNES (7 dígitos).".to_string(),
        ),
        "total_population" => (
            "total_population".to_string(),
            "População residente total na unidade territorial.".to_string(),
            "Total resident population in the territorial unit.".to_string(),
            "Población residente total en la unidad territorial.".to_string(),
        ),
        "indicator_code" => (
            "indicator_code".to_string(),
            "Código canônico do indicador de saúde (ex.: código GHO da OMS).".to_string(),
            "Canonical health indicator code (e.g., WHO GHO indicator code).".to_string(),
            "Código canónico del indicador de salud (ej.: código GHO de la OMS).".to_string(),
        ),
        "numeric_value" => (
            "numeric_value".to_string(),
            "Valor numérico observado ou estimado do indicador.".to_string(),
            "Observed or estimated numeric value of the indicator.".to_string(),
            "Valor numérico observado o estimado del indicador.".to_string(),
        ),
        "total_inpatient_beds" => (
            "QT_SUS + QT_NSUS".to_string(),
            "Leitos de internação existentes, sem os complementares (UTI e cuidados intermediários).".to_string(),
            "Existing inpatient beds, excluding complementary beds (ICU and intermediate care).".to_string(),
            "Camas de internación existentes, sin las complementarias (UCI y cuidados intermedios).".to_string(),
        ),
        "total_inpatient_beds_sus" => (
            "QT_SUS".to_string(),
            "Leitos de internação do SUS, sem os complementares (UTI e cuidados intermediários).".to_string(),
            "SUS inpatient beds, excluding complementary beds (ICU and intermediate care).".to_string(),
            "Camas de internación del SUS, sin las complementarias (UCI y cuidados intermedios).".to_string(),
        ),
        "mean_income_per_capita_brl" => (
            "13431".to_string(),
            "Rendimento domiciliar per capita médio mensal dos moradores, em reais de 2022 (SIDRA 10295).".to_string(),
            "Mean monthly household income per capita of residents, in 2022 reais (SIDRA 10295).".to_string(),
            "Ingreso domiciliario per cápita medio mensual de los residentes, en reales de 2022 (SIDRA 10295).".to_string(),
        ),
        "median_income_per_capita_brl" => (
            "13534".to_string(),
            "Rendimento domiciliar per capita mediano mensal dos moradores, em reais de 2022 (SIDRA 10295).".to_string(),
            "Median monthly household income per capita of residents, in 2022 reais (SIDRA 10295).".to_string(),
            "Ingreso domiciliario per cápita mediano mensual de los residentes, en reales de 2022 (SIDRA 10295).".to_string(),
        ),
        _ => {
            let readable = canonical_name.replace('_', " ");
            (
                canonical_name.to_string(),
                format!("Variável canônica '{readable}' da fonte {source_id}."),
                format!("Canonical variable '{readable}' from source {source_id}."),
                format!("Variable canónica '{readable}' de la fuente {source_id}."),
            )
        }
    }
}
