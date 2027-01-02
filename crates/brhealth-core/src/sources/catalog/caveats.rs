// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Limitações e citação recomendada de cada fonte.

pub(super) fn source_caveats_and_citation(
    id: &str,
    display_name: &str,
    agency: &str,
    requires_auth: bool,
) -> (String, String, String, String) {
    match id {
        "datasus.sim" => (
            "Anos mais recentes podem ser preliminares; avalie a proporção de causas mal definidas (CID-10 R00–R99) e utilize padronização etária para comparações inter-regionais.".to_string(),
            "Most recent years may be preliminary; monitor the share of ill-defined causes (ICD-10 R00–R99) and use age standardization for inter-regional comparisons.".to_string(),
            "Los años más recientes pueden ser preliminares; evalúe la proporción de causas mal definidas (CIE-10 R00–R99) y utilice estandarización por edad para comparaciones interregionales.".to_string(),
            "Brasil. Ministério da Saúde. DATASUS. Sistema de Informações sobre Mortalidade (SIM). Brasília: MS.".to_string(),
        ),
        "datasus.sih" => (
            "Cobre exclusivamente internações financiadas pelo SUS (AIH), não contemplando a rede privada/suplementar; uma mesma pessoa pode gerar múltiplas AIHs no mesmo ano.".to_string(),
            "Covers exclusively SUS-funded hospital admissions (AIH), excluding private/supplementary care; a single patient may account for multiple admissions in the same year.".to_string(),
            "Cubre exclusivamente hospitalizaciones financiadas por el SUS (AIH), excluyendo la red privada/suplementaria; una misma persona puede generar múltiples AIH en un mismo año.".to_string(),
            "Brasil. Ministério da Saúde. DATASUS. Sistema de Informações Hospitalares do SUS (SIH-SUS). Brasília: MS.".to_string(),
        ),
        "datasus.sinasc" => (
            "Verifique a completude de variáveis socioeconômicas maternas (escolaridade e raça/cor) e de consultas pré-natal, especialmente em séries anteriores a 2011 devido à revisão da DNV.".to_string(),
            "Check completeness of maternal socioeconomic variables (education and race/color) and prenatal visits, especially prior to 2011 due to the Live Birth Certificate (DNV) revision.".to_string(),
            "Verifique la completitud de variables socioeconómicas maternas (escolaridad y raza/color) y controles prenatales, especialmente antes de 2011 por la revisión de la DNV.".to_string(),
            "Brasil. Ministério da Saúde. DATASUS. Sistema de Informações sobre Nascidos Vivos (SINASC). Brasília: MS.".to_string(),
        ),
        "datasus.sinan" => (
            "Dados de notificação compulsória estão sujeitos a atraso de digitação, encerramento tardio de casos e subnotificação em períodos epidêmicos.".to_string(),
            "Notifiable disease records are subject to reporting delays, late case closure, and underreporting during epidemic surges.".to_string(),
            "Los datos de notificación obligatoria están sujetos a retrasos de registro, cierre tardío de casos y subnotificación durante brotes epidémicos.".to_string(),
            "Brasil. Ministério da Saúde. DATASUS/SVSA. Sistema de Informação de Agravos de Notificação (SINAN). Brasília: MS.".to_string(),
        ),
        "datasus.sisab" => (
            "Produção e cobertura da Atenção Primária à Saúde (e-SUS APS); mudanças metodológicas de financiamento (Previne Brasil / cofinanciamento APS) afetam séries temporais de cadastro.".to_string(),
            "Primary Health Care production and coverage (e-SUS APS); federal financing methodology changes affect longitudinal enrollment time series.".to_string(),
            "Producción y cobertura de la Atención Primaria de Salud (e-SUS APS); los cambios metodológicos de financiamiento afectan las series temporales de registro.".to_string(),
            "Brasil. Ministério da Saúde. SAPS. Sistema de Informação em Saúde para a Atenção Básica (SISAB). Brasília: MS.".to_string(),
        ),
        "datasus.cnes" => (
            "Cadastro mensal de estabelecimentos, leitos e equipes; recomenda-se filtrar por competência (ano/mês) e distinguir leitos SUS de leitos não-SUS.".to_string(),
            "Monthly registry of health facilities, beds, and teams; filter by competence (year/month) and distinguish SUS vs. non-SUS beds.".to_string(),
            "Registro mensual de establecimientos, camas y equipos; se recomienda filtrar por competencia (año/mes) y distinguir camas SUS de camas no SUS.".to_string(),
            "Brasil. Ministério da Saúde. DATASUS. Cadastro Nacional de Estabelecimentos de Saúde (CNES). Brasília: MS.".to_string(),
        ),
        "datasus.popsvs" => (
            "Estimativas para 1º de julho, ajustadas às projeções do IBGE: diferem da contagem do Censo. A idade 80 reúne 80 anos ou mais. Menos precisas em municípios pequenos.".to_string(),
            "Estimates for July 1st, adjusted to IBGE projections: they differ from the Census count. Age 80 means 80 or older. Less precise in small municipalities.".to_string(),
            "Estimaciones al 1 de julio, ajustadas a las proyecciones del IBGE: difieren del conteo del Censo. La edad 80 reúne 80 años o más. Menos precisas en municipios pequeños.".to_string(),
            "Brasil. Ministério da Saúde. SVSA. População residente: estudo de estimativas populacionais para os municípios, desagregadas por sexo e idade. Brasília: MS.".to_string(),
        ),
        "ibge.censo" => (
            "Censos demográficos possuem periodicidade decenal (com adiamento do Censo 2020 para 2022); para anos intercensitários utilize estimativas populacionais ou projeções oficiais.".to_string(),
            "Demographic censuses are decennial (with the 2020 Census postponed to 2022); use official population estimates or projections for intercensal years.".to_string(),
            "Los censos demográficos son decenales (con el Censo 2020 pospuesto a 2022); utilice estimaciones o proyecciones oficiales para años intercensales.".to_string(),
            "IBGE — Instituto Brasileiro de Geografia e Estatística. Censo Demográfico. Rio de Janeiro: IBGE.".to_string(),
        ),
        "global.who_gho" => (
            "Indicadores modelados e reportados por Estados-Membros da OMS; verifique intervalos de incerteza (low/high bound) e desagregações por sexo/idade antes de comparar países.".to_string(),
            "WHO Member State reported and modeled indicators; inspect uncertainty bounds (low/high) and sex/age disaggregations before cross-country comparisons.".to_string(),
            "Indicadores reportados y modelados por Estados Miembros de la OMS; verifique los intervalos de incertidumbre y desagregaciones por sexo/edad antes de comparar países.".to_string(),
            "World Health Organization (WHO). Global Health Observatory (GHO) Data Repository. Geneva: WHO.".to_string(),
        ),
        "global.openaq" => (
            "Rede heterogênea de estações de referência e sensores de baixo custo; sem filtro, traz só as estações da CETESB (SP). Verifique a calibração e a cobertura espacial.".to_string(),
            "Heterogeneous network of reference monitors and low-cost sensors; without a filter, returns only CETESB stations (São Paulo). Check calibration and spatial coverage.".to_string(),
            "Red heterogénea de estaciones de referencia y sensores de bajo costo; sin filtro, trae solo las estaciones de CETESB (São Paulo). Verifique la calibración y la cobertura espacial.".to_string(),
            "OpenAQ. Open Air Quality Data Platform. Washington, DC: OpenAQ.".to_string(),
        ),
        "environmental.inmet" => (
            "Estações meteorológicas automáticas podem apresentar falhas pontuais de sensores (lacunas horárias/diárias); recomenda-se auditar taxas de nulidade antes de agregações climáticas.".to_string(),
            "Automated weather stations may exhibit intermittent sensor outages (hourly/daily gaps); audit missingness rates before computing climate aggregates.".to_string(),
            "Las estaciones meteorológicas automáticas pueden presentar fallas intermitentes de sensores (brechas horarias/diarias); audite la proporción de nulos antes de agregar.".to_string(),
            "Brasil. Instituto Nacional de Meteorologia (INMET). Banco de Dados Meteorológicos (BDMEP). Brasília: INMET.".to_string(),
        ),
        _ => {
            let auth_pt = if requires_auth {
                " Requer credenciais ou chave de API configuradas no ambiente."
            } else {
                ""
            };
            let auth_en = if requires_auth {
                " Requires credentials or an API key configured in the environment."
            } else {
                ""
            };
            let auth_es = if requires_auth {
                " Requiere credenciales o clave de API configuradas en el entorno."
            } else {
                ""
            };
            (
                format!(
                    "Verifique completude, periodicidade oficial e notas técnicas de {display_name} ({agency}) antes de inferências causais ou comparações temporais.{auth_pt}"
                ),
                format!(
                    "Verify completeness, official update cadence, and technical notes for {display_name} ({agency}) before causal inference or longitudinal comparisons.{auth_en}"
                ),
                format!(
                    "Verifique la completitud, periodicidad oficial y notas técnicas de {display_name} ({agency}) antes de inferencias causales o comparaciones longitudinales.{auth_es}"
                ),
                format!("{agency}. {display_name} ({id})."),
            )
        }
    }
}
